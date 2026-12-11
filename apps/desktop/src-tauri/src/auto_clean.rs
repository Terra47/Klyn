//! Limpeza automática: o modo sem janela (`--auto-clean`, chamado pelo Agendador de Tarefas do
//! Windows) e a execução manual "limpar agora". As duas passam pelo mesmo caminho da limpeza
//! manual: só pastas permitidas, itens parados há tempo, política de caminhos e quarentena.
//! Nunca apaga de vez, mesmo que o destino das Configurações seja "exclusão permanente".

use super::{env_var, now_ms, platform, StoreLedger};
use klyn_core::autoclean::{AutoCleanConfig, LastRun};
use klyn_core::cleanup::CleanupDestination;
use klyn_core::plan::ItemStatus;
use klyn_services::PlanIds;
use klyn_store::Store;

pub const LAST_KEY: &str = "auto_clean_last";
/// Nome da pasta de dados do aplicativo: o mesmo `identifier` do `tauri.conf.json`.
#[cfg_attr(not(windows), allow(dead_code))]
pub const IDENTIFIER: &str = "app.klyn.desktop";

pub fn load_config(store: &Store) -> AutoCleanConfig {
    AutoCleanConfig::from_settings(&|k| store.get_setting(k).ok().flatten())
}

pub fn save_config(store: &Store, cfg: &AutoCleanConfig) -> Result<(), String> {
    for (k, v) in cfg.to_settings() {
        store.set_setting(k, &v).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn load_last(store: &Store) -> Option<LastRun> {
    store
        .get_setting(LAST_KEY)
        .ok()
        .flatten()
        .and_then(|v| LastRun::decode(&v))
}

/// Faz uma rodada com a configuração salva. `None` se a função está desligada.
/// O resultado também é guardado para a interface mostrar e as ações vão para o diário.
pub fn run_once(store: &mut Store, qdir: &str, force: bool) -> Option<LastRun> {
    let cfg = load_config(store);
    if !cfg.enabled && !force {
        return None;
    }
    let now = now_ms();
    let mut run = LastRun {
        at_ms: now as i64,
        ..LastRun::default()
    };
    let destination = store
        .get_setting("cleanup_destination")
        .ok()
        .flatten()
        .map_or(CleanupDestination::Quarantine, |v| {
            CleanupDestination::from_code(Some(&v))
        });
    let recycle = destination == CleanupDestination::Recycle;
    if !recycle && qdir.is_empty() {
        run.error = Some("pasta da quarentena indisponível".to_owned());
        let _ = store.set_setting(LAST_KEY, &run.encode());
        return Some(run);
    }
    let scanner = platform::file_scanner();
    let selections = klyn_services::autoclean::select(
        scanner.as_ref(),
        &cfg.categories,
        &env_var,
        now as u64,
        &|c| cfg.age_for(c),
    );
    let ids = PlanIds::default();
    let policy = platform::policy();
    for sel in selections {
        run.skipped_recent += sel.skipped_recent;
        if sel.items.is_empty() {
            continue;
        }
        let plan =
            match klyn_services::cleanup::plan_cleanup(&ids, &sel.category, &sel.paths(), &env_var)
            {
                Ok(p) => p,
                Err(e) => {
                    run.failed += u32::try_from(sel.items.len()).unwrap_or(u32::MAX);
                    run.error.get_or_insert_with(|| e.to_string());
                    continue;
                }
            };
        let done = if sel.category == klyn_core::cleanup::DOWNLOADS {
            // Pasta pessoal: sempre quarentena (restaurável), nunca Lixeira nem exclusão direta.
            // A pessoa marcou esta pasta de propósito nas Configurações; a confirmação reforçada
            // da política vale só para ela.
            if qdir.is_empty() {
                continue;
            }
            let fs = platform::quarantine_fs();
            let ledger = StoreLedger(store);
            klyn_services::cleanup::quarantine_plan_preconfirmed(
                plan,
                &sel.category,
                &policy,
                fs.as_ref(),
                &ledger,
                qdir,
                now as i64,
            )
        } else if recycle {
            klyn_services::cleanup::delete_plan(plan, &policy, &platform::recycle_path)
        } else {
            let fs = platform::quarantine_fs();
            let ledger = StoreLedger(store);
            klyn_services::cleanup::quarantine_plan(
                plan,
                &sel.category,
                &policy,
                fs.as_ref(),
                &ledger,
                qdir,
                now as i64,
            )
        };
        match done {
            Ok((approved, result)) => {
                for o in result.items() {
                    let ok = matches!(o.status, ItemStatus::Succeeded);
                    if ok {
                        run.moved += 1;
                        let path = approved
                            .plan()
                            .items()
                            .iter()
                            .find(|i| i.id == o.item_id)
                            .map(|i| i.operation.target());
                        run.bytes += sel
                            .items
                            .iter()
                            .find(|(p, _)| Some(p) == path.as_ref())
                            .map_or(0, |(_, b)| *b);
                    } else if matches!(o.status, ItemStatus::Failed { .. }) {
                        run.failed += 1;
                    }
                }
                let _ = store.journal_record(&approved, &result, now as i64);
            }
            Err(e) => {
                run.failed += u32::try_from(sel.items.len()).unwrap_or(u32::MAX);
                run.error.get_or_insert_with(|| e.to_string());
            }
        }
    }
    let _ = store.set_setting(LAST_KEY, &run.encode());
    Some(run)
}

/// Pasta de dados do aplicativo, sem precisar abrir a janela (mesmo lugar que o Tauri usa).
#[cfg(windows)]
pub fn data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join(IDENTIFIER))
}

#[cfg(not(windows))]
pub fn data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
        })
        .map(|d| d.join(IDENTIFIER))
}

/// Ponto de entrada de `klyn-desktop.exe --auto-clean`: sem janela, termina sozinho.
/// Código de saída: 0 = rodou (ou está desligada), 1 = não foi possível rodar.
pub fn run_headless() -> i32 {
    let Some(dir) = data_dir() else {
        return 1;
    };
    let Ok(mut store) = Store::open(&dir.join("klyn.db")) else {
        return 1;
    };
    let qdir = dir.join("quarantine").to_string_lossy().into_owned();
    match run_once(&mut store, &qdir, false) {
        Some(r) if r.error.is_some() && r.moved == 0 => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn identifier_matches_tauri_conf() {
        let conf = include_str!("../tauri.conf.json");
        assert!(conf.contains(&format!("\"identifier\": \"{}\"", super::IDENTIFIER)));
    }
}

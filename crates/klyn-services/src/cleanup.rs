//! Limpeza com quarentena: monta o plano (só itens das categorias documentadas), aprova pela
//! política e executa movendo cada item para a quarentena, sem apagar nada de vez. Restaurar e
//! esvaziar (fim do prazo) também passam por aqui. O que fica registrado é o chamador quem grava.

use crate::{PlanIds, ServiceError};
use klyn_core::cleanup::{category, NotInCategory};
use klyn_core::plan::{
    ApprovedPlan, FailureKind, ItemOutcome, ItemStatus, Operation, Plan, PlanItem, PlanResult,
};
use klyn_core::policy::Policy;
use klyn_platform::{PlatformError, QuarantineFs};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CleanupError {
    #[error("categoria desconhecida: {0}")]
    UnknownCategory(String),
    #[error("o tipo de limpeza não corresponde à categoria (com ou sem administrador)")]
    NeedsElevation,
    #[error("o item não pertence à categoria: {path} ({reason:?})")]
    NotInCategory { path: String, reason: NotInCategory },
    #[error("nenhum item selecionado")]
    NothingSelected,
    #[error(transparent)]
    Service(#[from] ServiceError),
}

/// Registro da quarentena (implementado pelo shell sobre o banco). Cada reserva vira o nome da
/// pasta do item, então é feita **antes** de mexer no disco.
pub trait QuarantineLedger {
    fn reserve(&self, category: &str, original_path: &str, now_ms: i64) -> Result<i64, String>;
    /// O item foi movido: grava o destino, o tipo e o tamanho.
    fn finish(&self, id: i64, stored_path: &str, is_dir: bool, bytes: u64) -> Result<(), String>;
    /// A movimentação falhou: descarta a reserva.
    fn discard(&self, id: i64);
}

/// Monta o plano de limpeza de itens de uma categoria comum (quarentena). Nada é executado aqui.
pub fn plan_cleanup(
    ids: &PlanIds,
    category_id: &str,
    paths: &[String],
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Plan, CleanupError> {
    build_plan(ids, category_id, paths, env, false)
}

/// Igual a [`plan_cleanup`], mas só para categorias que exigem administrador (ex.: Windows\Temp).
/// Esses itens são apagados de vez pelo auxiliar elevado, depois da pré-visualização e do UAC.
pub fn plan_elevated_cleanup(
    ids: &PlanIds,
    category_id: &str,
    paths: &[String],
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Plan, CleanupError> {
    build_plan(ids, category_id, paths, env, true)
}

fn build_plan(
    ids: &PlanIds,
    category_id: &str,
    paths: &[String],
    env: &dyn Fn(&str) -> Option<String>,
    elevated: bool,
) -> Result<Plan, CleanupError> {
    if category_id == klyn_core::cleanup::USER_FILES {
        return build_user_files_plan(ids, paths, elevated);
    }
    let cat =
        category(category_id).ok_or_else(|| CleanupError::UnknownCategory(category_id.into()))?;
    if cat.needs_elevation != elevated {
        return Err(CleanupError::NeedsElevation);
    }
    if paths.is_empty() {
        return Err(CleanupError::NothingSelected);
    }
    let mut items = Vec::with_capacity(paths.len());
    for (i, path) in paths.iter().enumerate() {
        cat.check_item(path, env)
            .map_err(|reason| CleanupError::NotInCategory {
                path: path.clone(),
                reason,
            })?;
        items.push(PlanItem {
            id: u32::try_from(i + 1).unwrap_or(u32::MAX),
            operation: Operation::DeletePath { path: path.clone() },
        });
    }
    Ok(Plan::new(ids.next(), items).map_err(ServiceError::from)?)
}

/// Arquivos que a pessoa escolheu (pesquisa/varredura): só caminhos absolutos bem formados; o resto
/// é a política (sistema, Arquivos de Programas, pastas pessoais...) na revisão e na execução.
fn build_user_files_plan(
    ids: &PlanIds,
    paths: &[String],
    elevated: bool,
) -> Result<Plan, CleanupError> {
    if elevated {
        return Err(CleanupError::NeedsElevation);
    }
    if paths.is_empty() {
        return Err(CleanupError::NothingSelected);
    }
    let mut items = Vec::with_capacity(paths.len());
    for (i, path) in paths.iter().enumerate() {
        klyn_core::path::NormalizedPath::parse(path).map_err(|_| CleanupError::NotInCategory {
            path: path.clone(),
            reason: NotInCategory::InvalidPath,
        })?;
        items.push(PlanItem {
            id: u32::try_from(i + 1).unwrap_or(u32::MAX),
            operation: Operation::DeletePath { path: path.clone() },
        });
    }
    Ok(Plan::new(ids.next(), items).map_err(ServiceError::from)?)
}

fn failed(kind: FailureKind, detail: impl Into<String>) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.into()),
    }
}

fn from_platform(e: &PlatformError) -> ItemStatus {
    match e {
        PlatformError::AccessDenied => failed(FailureKind::AccessDenied, e.to_string()),
        other => failed(FailureKind::Other, other.to_string()),
    }
}

/// Aprova o plano pela política (itens que pedem confirmação reforçada ou são recusados barram
/// tudo) e move cada item para `quarantine_dir`. Um item que falha não impede os outros.
pub fn quarantine_plan(
    plan: Plan,
    category_id: &str,
    policy: &Policy,
    fs: &dyn QuarantineFs,
    ledger: &dyn QuarantineLedger,
    quarantine_dir: &str,
    now_ms: i64,
) -> Result<(ApprovedPlan, PlanResult), CleanupError> {
    quarantine_plan_inner(
        plan,
        category_id,
        policy,
        fs,
        ledger,
        quarantine_dir,
        now_ms,
        false,
    )
}

/// Como [`quarantine_plan`], mas aceita itens que pedem confirmação reforçada (pasta pessoal).
/// Só para a limpeza automática de Downloads, que a pessoa ligou de propósito: itens recusados
/// pela política continuam barrando tudo, e o destino é sempre a quarentena.
pub fn quarantine_plan_preconfirmed(
    plan: Plan,
    category_id: &str,
    policy: &Policy,
    fs: &dyn QuarantineFs,
    ledger: &dyn QuarantineLedger,
    quarantine_dir: &str,
    now_ms: i64,
) -> Result<(ApprovedPlan, PlanResult), CleanupError> {
    quarantine_plan_inner(
        plan,
        category_id,
        policy,
        fs,
        ledger,
        quarantine_dir,
        now_ms,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn quarantine_plan_inner(
    plan: Plan,
    category_id: &str,
    policy: &Policy,
    fs: &dyn QuarantineFs,
    ledger: &dyn QuarantineLedger,
    quarantine_dir: &str,
    now_ms: i64,
    allow_strong: bool,
) -> Result<(ApprovedPlan, PlanResult), CleanupError> {
    let confirmed: Vec<u32> = if allow_strong {
        plan.items().iter().map(|i| i.id).collect()
    } else {
        Vec::new()
    };
    let approved = plan
        .approve(policy, &confirmed)
        .map_err(ServiceError::from)?;
    let outcomes = approved
        .plan()
        .items()
        .iter()
        .map(|item| ItemOutcome {
            item_id: item.id,
            status: move_one(
                item,
                category_id,
                policy,
                fs,
                ledger,
                quarantine_dir,
                now_ms,
                allow_strong,
            ),
        })
        .collect();
    let result = PlanResult::new(&approved, outcomes).map_err(ServiceError::from)?;
    Ok((approved, result))
}

#[allow(clippy::too_many_arguments)]
fn move_one(
    item: &PlanItem,
    category_id: &str,
    policy: &Policy,
    fs: &dyn QuarantineFs,
    ledger: &dyn QuarantineLedger,
    quarantine_dir: &str,
    now_ms: i64,
    allow_strong: bool,
) -> ItemStatus {
    let Operation::DeletePath { path } = &item.operation else {
        return failed(FailureKind::Other, "operação inesperada");
    };
    // Revalida logo antes de agir: o plano pode ter ficado parado.
    let verdict = policy.check_path(path);
    let ok = match verdict {
        klyn_core::policy::Verdict::Allow => true,
        klyn_core::policy::Verdict::RequireStrongConfirmation(_) => allow_strong,
        klyn_core::policy::Verdict::Deny(_) => false,
    };
    if !ok {
        return failed(FailureKind::PolicyDenied, "recusado pela política");
    }
    let id = match ledger.reserve(category_id, path, now_ms) {
        Ok(id) => id,
        Err(e) => return failed(FailureKind::Other, format!("registro da quarentena: {e}")),
    };
    let name = path.rsplit(['\\', '/']).next().unwrap_or("item");
    let stored = klyn_core::path::join(
        &klyn_core::path::join(quarantine_dir, &id.to_string()),
        name,
    );
    match fs.move_in(path, &stored) {
        Ok(moved) => match ledger.finish(id, &stored, moved.is_dir, moved.bytes) {
            Ok(()) => ItemStatus::Succeeded,
            // O item está na quarentena mas sem registro completo: avisa, não esconde.
            Err(e) => failed(
                FailureKind::Other,
                format!("movido, mas o registro falhou ({e}); procure em {stored}"),
            ),
        },
        Err(e) => {
            ledger.discard(id);
            match e {
                PlatformError::Os(ref m) if m.contains("não foi possível ler") => {
                    ItemStatus::Skipped
                }
                other => from_platform(&other),
            }
        }
    }
}

/// Aprova o plano pela política e o entrega ao auxiliar elevado (UAC). O auxiliar revalida tudo
/// por conta própria; aqui só se devolve o que ele relatou, nunca um sucesso inventado.
pub fn run_elevated(
    plan: Plan,
    policy: &Policy,
    elevation: &dyn klyn_platform::Elevation,
) -> Result<(ApprovedPlan, PlanResult), CleanupError> {
    let approved = plan.approve(policy, &[]).map_err(ServiceError::from)?;
    let result = elevation
        .execute(&approved, &[])
        .map_err(ServiceError::from)?;
    Ok((approved, result))
}

/// Exclusão permanente sem administrador (categorias comuns, só se o usuário habilitou).
/// Aprova pela política e apaga item a item com `delete`, revalidando cada caminho antes.
pub fn delete_plan(
    plan: Plan,
    policy: &Policy,
    delete: &dyn Fn(&str, &Policy) -> ItemStatus,
) -> Result<(ApprovedPlan, PlanResult), CleanupError> {
    let approved = plan.approve(policy, &[]).map_err(ServiceError::from)?;
    let mut items = Vec::with_capacity(approved.plan().items().len());
    for item in approved.plan().items() {
        let status = match &item.operation {
            Operation::DeletePath { path } => {
                if policy.check_path(path) == klyn_core::policy::Verdict::Allow {
                    delete(path, policy)
                } else {
                    failed(FailureKind::PolicyDenied, "recusado pela política")
                }
            }
            _ => failed(FailureKind::Other, "operação inesperada"),
        };
        items.push(ItemOutcome {
            item_id: item.id,
            status,
        });
    }
    let result = PlanResult::new(&approved, items).map_err(ServiceError::from)?;
    Ok((approved, result))
}

/// Devolve um item guardado ao lugar de origem. A política confere o caminho de origem antes.
pub fn restore(
    fs: &dyn QuarantineFs,
    policy: &Policy,
    stored_path: &str,
    original_path: &str,
) -> Result<(), String> {
    if policy.check_path(original_path) != klyn_core::policy::Verdict::Allow {
        return Err("a política recusa restaurar para este caminho".to_owned());
    }
    fs.move_out(stored_path, original_path)
        .map_err(|e| e.to_string())
}

/// Apaga de vez um item guardado. Só caminhos **dentro** da pasta da quarentena são aceitos.
pub fn purge(fs: &dyn QuarantineFs, quarantine_dir: &str, stored_path: &str) -> Result<(), String> {
    use klyn_core::path::NormalizedPath;
    let root = NormalizedPath::parse(quarantine_dir).map_err(|e| e.to_string())?;
    let item = NormalizedPath::parse(stored_path).map_err(|e| e.to_string())?;
    let (rc, ic) = (root.components(), item.components());
    if root.drive() != item.drive() || ic.len() <= rc.len() || ic[..rc.len()] != *rc {
        return Err("o item não está dentro da quarentena".to_owned());
    }
    fs.remove_stored(stored_path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::policy::PolicyContext;
    use klyn_platform::{Moved, Result as PResult};
    use std::sync::Mutex;

    fn env(name: &str) -> Option<String> {
        match name {
            "TEMP" => Some("C:\\Users\\Ana\\AppData\\Local\\Temp".into()),
            "SystemRoot" => Some("C:\\Windows".into()),
            _ => None,
        }
    }
    const T: &str = "C:\\Users\\Ana\\AppData\\Local\\Temp";
    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "Ana".into(),
            own_pid: 1,
        })
    }

    #[derive(Default)]
    struct FakeFs {
        moved: Mutex<Vec<(String, String)>>,
        fail_on: Option<String>,
    }
    impl QuarantineFs for FakeFs {
        fn move_in(&self, s: &str, d: &str) -> PResult<Moved> {
            if self.fail_on.as_deref() == Some(s) {
                return Err(PlatformError::AccessDenied);
            }
            self.moved.lock().unwrap().push((s.into(), d.into()));
            Ok(Moved {
                is_dir: false,
                bytes: 7,
            })
        }
        fn move_out(&self, _: &str, _: &str) -> PResult<()> {
            Ok(())
        }
        fn remove_stored(&self, _: &str) -> PResult<()> {
            Ok(())
        }
    }
    #[derive(Default)]
    struct FakeLedger {
        next: Mutex<i64>,
        finished: Mutex<Vec<(i64, String)>>,
        discarded: Mutex<Vec<i64>>,
    }
    impl QuarantineLedger for FakeLedger {
        fn reserve(&self, _: &str, _: &str, _: i64) -> Result<i64, String> {
            let mut n = self.next.lock().unwrap();
            *n += 1;
            Ok(*n)
        }
        fn finish(&self, id: i64, stored: &str, _: bool, _: u64) -> Result<(), String> {
            self.finished.lock().unwrap().push((id, stored.into()));
            Ok(())
        }
        fn discard(&self, id: i64) {
            self.discarded.lock().unwrap().push(id);
        }
    }

    #[test]
    fn plan_only_accepts_items_of_the_category_and_never_elevated_ones() {
        let ids = PlanIds::default();
        let ok = plan_cleanup(&ids, "user_temp", &[format!("{T}\\a.tmp")], &env).unwrap();
        assert_eq!(ok.items().len(), 1);
        let outside = plan_cleanup(
            &ids,
            "user_temp",
            &["C:\\Users\\Ana\\Documents\\tese.docx".into()],
            &env,
        );
        assert!(matches!(outside, Err(CleanupError::NotInCategory { .. })));
        assert!(matches!(
            plan_cleanup(&ids, "windows_temp", &["C:\\Windows\\Temp\\x".into()], &env),
            Err(CleanupError::NeedsElevation)
        ));
        assert!(matches!(
            plan_cleanup(&ids, "nada", &["x".into()], &env),
            Err(CleanupError::UnknownCategory(_))
        ));
        assert!(matches!(
            plan_cleanup(&ids, "user_temp", &[], &env),
            Err(CleanupError::NothingSelected)
        ));
    }

    struct FakeElevation;
    impl klyn_platform::Elevation for FakeElevation {
        fn execute(&self, plan: &ApprovedPlan, _c: &[u32]) -> PResult<PlanResult> {
            let items = plan
                .plan()
                .items()
                .iter()
                .map(|i| ItemOutcome {
                    item_id: i.id,
                    status: ItemStatus::Succeeded,
                })
                .collect();
            Ok(PlanResult::new(plan, items).unwrap())
        }
    }

    #[test]
    fn elevated_plans_only_for_elevated_categories_and_only_inside_them() {
        let ids = PlanIds::default();
        let ok = plan_elevated_cleanup(
            &ids,
            "windows_temp",
            &["C:\\Windows\\Temp\\x.tmp".into()],
            &env,
        )
        .unwrap();
        assert_eq!(ok.items().len(), 1);
        // Categoria comum não passa pelo caminho elevado, e vice-versa.
        assert!(matches!(
            plan_elevated_cleanup(&ids, "user_temp", &[format!("{T}\\a")], &env),
            Err(CleanupError::NeedsElevation)
        ));
        // Fora da pasta da categoria (inclusive a própria pasta e outras pastas do Windows).
        for bad in [
            "C:\\Windows\\Temp",
            "C:\\Windows\\System32\\drivers",
            "C:\\Windows\\Temp\\a\\b",
        ] {
            assert!(
                plan_elevated_cleanup(&ids, "windows_temp", &[bad.into()], &env).is_err(),
                "{bad}"
            );
        }
        let (approved, result) = run_elevated(ok, &policy(), &FakeElevation).unwrap();
        assert_eq!(approved.plan().items().len(), 1);
        assert_eq!(result.items().len(), 1);
    }

    #[test]
    fn permanent_delete_revalidates_each_path_and_isolates_failures() {
        let ids = PlanIds::default();
        let plan = plan_cleanup(
            &ids,
            "user_temp",
            &[format!("{T}\\a"), format!("{T}\\b")],
            &env,
        )
        .unwrap();
        let seen = Mutex::new(Vec::new());
        let del = |p: &str, _: &Policy| {
            seen.lock().unwrap().push(p.to_owned());
            if p.ends_with('b') {
                failed(FailureKind::AccessDenied, "negado")
            } else {
                ItemStatus::Succeeded
            }
        };
        let (_, result) = delete_plan(plan, &policy(), &del).unwrap();
        assert_eq!(seen.lock().unwrap().len(), 2);
        assert_eq!(result.items()[0].status, ItemStatus::Succeeded);
        assert!(matches!(
            result.items()[1].status,
            ItemStatus::Failed { .. }
        ));
    }

    #[test]
    fn one_bad_item_in_the_selection_blocks_the_whole_plan() {
        let ids = PlanIds::default();
        let r = plan_cleanup(
            &ids,
            "user_temp",
            &[format!("{T}\\ok"), "C:\\Windows\\System32\\x".into()],
            &env,
        );
        assert!(r.is_err());
    }

    #[test]
    fn quarantines_each_item_under_its_reserved_id_and_isolates_failures() {
        let ids = PlanIds::default();
        let plan = plan_cleanup(
            &ids,
            "user_temp",
            &[format!("{T}\\a.tmp"), format!("{T}\\b.tmp")],
            &env,
        )
        .unwrap();
        let fs = FakeFs {
            fail_on: Some(format!("{T}\\b.tmp")),
            ..Default::default()
        };
        let ledger = FakeLedger::default();
        let (_, result) =
            quarantine_plan(plan, "user_temp", &policy(), &fs, &ledger, "C:\\Q", 1000).unwrap();
        let st: Vec<_> = result.items().iter().map(|i| i.status.clone()).collect();
        assert_eq!(st[0], ItemStatus::Succeeded);
        assert!(matches!(
            st[1],
            ItemStatus::Failed {
                kind: FailureKind::AccessDenied,
                ..
            }
        ));
        assert_eq!(fs.moved.lock().unwrap()[0].1, "C:\\Q\\1\\a.tmp");
        assert_eq!(ledger.finished.lock().unwrap().len(), 1);
        assert_eq!(*ledger.discarded.lock().unwrap(), vec![2]);
    }

    #[test]
    fn downloads_needs_the_preconfirmed_path_and_still_obeys_denials() {
        let env = |n: &str| (n == "USERPROFILE").then(|| "C:\\Users\\Ana".to_owned());
        let file = "C:\\Users\\Ana\\Downloads\\velho.iso".to_owned();
        let ids = PlanIds::default();
        let fs = FakeFs::default();
        let ledger = FakeLedger::default();
        let plan = plan_cleanup(&ids, "downloads", std::slice::from_ref(&file), &env).unwrap();
        // O caminho comum recusa: pasta pessoal pede confirmação reforçada.
        assert!(quarantine_plan(plan, "downloads", &policy(), &fs, &ledger, "C:\\Q", 1).is_err());
        assert!(fs.moved.lock().unwrap().is_empty());
        let plan = plan_cleanup(&ids, "downloads", &[file], &env).unwrap();
        let (_, result) =
            quarantine_plan_preconfirmed(plan, "downloads", &policy(), &fs, &ledger, "C:\\Q", 1)
                .unwrap();
        assert_eq!(result.items()[0].status, ItemStatus::Succeeded);
        // Fora da pasta Downloads (e o que a política nega) não entra.
        assert!(plan_cleanup(
            &ids,
            "downloads",
            &["C:\\Users\\Ana\\Documents\\a.txt".to_owned()],
            &env
        )
        .is_err());
    }

    #[test]
    fn purge_only_touches_paths_inside_the_quarantine_folder() {
        let fs = FakeFs::default();
        assert!(purge(&fs, "C:\\Q", "C:\\Q\\3\\a.tmp").is_ok());
        assert!(purge(&fs, "C:\\Q", "C:\\Q").is_err());
        assert!(purge(&fs, "C:\\Q", "C:\\Users\\Ana\\Documents\\x").is_err());
        assert!(purge(&fs, "C:\\Q", "C:\\Q\\..\\Users\\x").is_err());
    }

    #[test]
    fn restore_refuses_protected_destinations() {
        let fs = FakeFs::default();
        assert!(restore(&fs, &policy(), "C:\\Q\\1\\a", &format!("{T}\\a")).is_ok());
        assert!(restore(&fs, &policy(), "C:\\Q\\1\\a", "C:\\Windows\\System32\\a").is_err());
    }

    #[test]
    fn user_files_plan_accepts_any_absolute_path_but_the_policy_still_decides() {
        let ids = PlanIds::default();
        let ok = "D:\\Jogos\\velho.iso".to_owned();
        let plan = plan_cleanup(&ids, klyn_core::cleanup::USER_FILES, &[ok], &env).unwrap();
        assert!(plan.approve(&policy(), &[]).is_ok());
        for bad in [
            "C:\\Windows\\System32\\x.dll",
            "C:\\Program Files\\App\\a.exe",
            "C:\\Users\\Ana\\Documents\\tese.docx",
            "C:\\Users\\Bia\\foto.jpg",
        ] {
            let plan =
                plan_cleanup(&ids, klyn_core::cleanup::USER_FILES, &[bad.into()], &env).unwrap();
            assert!(plan.approve(&policy(), &[]).is_err(), "{bad}");
        }
        assert!(matches!(
            plan_cleanup(
                &ids,
                klyn_core::cleanup::USER_FILES,
                &["relativo\\a".into()],
                &env
            ),
            Err(CleanupError::NotInCategory { .. })
        ));
        assert!(matches!(
            plan_cleanup(&ids, klyn_core::cleanup::USER_FILES, &[], &env),
            Err(CleanupError::NothingSelected)
        ));
    }
}

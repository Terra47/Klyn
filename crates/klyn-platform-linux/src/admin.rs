//! Operações que só o auxiliar elevado (root) executa no Linux. Cada uma valida os argumentos de
//! novo: o auxiliar não confia no que recebe, mesmo depois de a política aprovar o plano.

use crate::cmd;
use klyn_core::plan::{FailureKind, ItemStatus, ServiceStartMode};
use klyn_core::policy::Policy;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

fn failed(kind: FailureKind, detail: impl Into<String>) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.into()),
    }
}

/// Pastas do sistema onde o Klyn pode apagar conteúdo como root. Mesmo que a política aceite
/// outro caminho, o auxiliar só age aqui.
const ELEVATED_ROOTS: &[&str] = &[
    "/var/cache/apt/archives/",
    "/var/cache/dnf/",
    "/var/cache/libdnf5/",
    "/var/cache/pacman/pkg/",
    "/var/cache/zypp/packages/",
    "/var/cache/PackageKit/",
    "/var/log/journal/",
    "/var/lib/systemd/coredump/",
    "/var/crash/",
];

/// Todos os níveis do caminho, de `/` até o pai, precisam pertencer ao root e não ser graváveis
/// por grupo ou outros. Assim ninguém sem privilégio consegue trocar uma pasta por um link
/// entre a conferência e a exclusão.
pub fn ancestors_are_root_only(path: &Path) -> Result<(), String> {
    let mut cur = path.parent();
    while let Some(dir) = cur {
        let meta = std::fs::symlink_metadata(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("{} é um link", dir.display()));
        }
        if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
            return Err(format!(
                "{} não é exclusiva do administrador",
                dir.display()
            ));
        }
        cur = dir.parent();
    }
    Ok(())
}

/// Apaga um item de uma pasta de sistema autorizada.
pub fn delete_system_path(requested: &str, policy: &Policy) -> ItemStatus {
    if !ELEVATED_ROOTS
        .iter()
        .any(|r| requested.starts_with(r) && requested.len() > r.len())
    {
        return failed(
            FailureKind::PolicyDenied,
            "o auxiliar só apaga em pastas de cache e registro do sistema",
        );
    }
    if let Err(why) = ancestors_are_root_only(Path::new(requested)) {
        return failed(FailureKind::PolicyDenied, why);
    }
    crate::fs::delete_path_safely(requested, policy)
}

pub fn valid_unit_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with(['-', '.'])
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@' | ':'))
}

const LONG: Duration = Duration::from_secs(60);
/// Remover pacote pode rodar scripts do dpkg: matar no meio deixaria o banco inconsistente.
const REMOVE_TIMEOUT: Duration = Duration::from_secs(600);

/// Pacotes além de `pkg` que a simulação (`apt-get -s remove`) diz que seriam removidos: linhas
/// `Remv nome [versão] ...`.
pub fn apt_extra_removals(sim: &str, pkg: &str) -> Vec<String> {
    sim.lines()
        .filter_map(|l| l.strip_prefix("Remv "))
        .filter_map(|r| r.split_whitespace().next())
        .map(|n| n.split(':').next().unwrap_or(n))
        .filter(|n| *n != pkg)
        .map(str::to_owned)
        .collect()
}

/// Muda o início de um serviço do systemd. Automático = habilitar; Manual = desabilitar (só
/// inicia quando alguém pede); Desativado = mascarar (nem sob demanda).
pub fn set_service_mode(name: &str, mode: ServiceStartMode) -> ItemStatus {
    if !valid_unit_name(name) {
        return failed(FailureKind::PolicyDenied, "nome de serviço recusado");
    }
    let unit = format!("{name}.service");
    let ok = |args: &[&str]| cmd::run("systemctl", args, LONG).is_some();
    let done = match mode {
        ServiceStartMode::Automatic => {
            let _ = ok(&["unmask", &unit]);
            ok(&["enable", &unit])
        }
        ServiceStartMode::Manual => {
            let _ = ok(&["unmask", &unit]);
            ok(&["disable", &unit])
        }
        ServiceStartMode::Disabled => ok(&["mask", &unit]),
    };
    if done {
        ItemStatus::Succeeded
    } else {
        failed(FailureKind::Other, "o systemd recusou a mudança")
    }
}

fn valid_package(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with(['-', '.', '+'])
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+' | ':' | '@'))
}

/// Remove um pacote pelo gerenciador da distribuição, sem apagar configurações dos outros
/// programas e sem `autoremove`.
pub fn remove_package(app_id: &str) -> ItemStatus {
    let Some((kind, pkg)) = app_id.split_once(':') else {
        return failed(
            FailureKind::PolicyDenied,
            "identificador de aplicativo inválido",
        );
    };
    if !valid_package(pkg) {
        return failed(FailureKind::PolicyDenied, "nome de pacote recusado");
    }
    let res = match kind {
        "dpkg" => {
            // O apt remove também quem depende do pacote; simula antes e recusa se for além dele.
            let env = [("DEBIAN_FRONTEND", "noninteractive")];
            let Some(sim) = cmd::run_env("apt-get", &["-s", "remove", pkg], &env, LONG) else {
                return failed(
                    FailureKind::Other,
                    "o apt não conseguiu simular a remoção; nada foi alterado",
                );
            };
            let extra = apt_extra_removals(&sim, pkg);
            if !extra.is_empty() {
                return failed(
                    FailureKind::PolicyDenied,
                    format!(
                        "a remoção levaria junto outros pacotes ({}); nada foi alterado",
                        extra.join(", ")
                    ),
                );
            }
            cmd::run_env("apt-get", &["remove", "-y", pkg], &env, REMOVE_TIMEOUT)
        }
        "pacman" => cmd::run("pacman", &["-R", "--noconfirm", pkg], LONG),
        "rpm" => {
            if cmd::find("dnf").is_some() {
                cmd::run("dnf", &["remove", "-y", pkg], LONG)
            } else if cmd::find("zypper").is_some() {
                cmd::run("zypper", &["--non-interactive", "remove", pkg], LONG)
            } else {
                cmd::run("yum", &["remove", "-y", pkg], LONG)
            }
        }
        "snap" => cmd::run("snap", &["remove", pkg], LONG),
        "flatpak" => cmd::run(
            "flatpak",
            &["uninstall", "-y", "--noninteractive", pkg],
            LONG,
        ),
        _ => {
            return failed(
                FailureKind::PolicyDenied,
                "gerenciador de pacotes desconhecido",
            )
        }
    };
    match res {
        Some(_) => ItemStatus::Succeeded,
        None => failed(
            FailureKind::Other,
            "o gerenciador de pacotes não concluiu a remoção",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::policy::PolicyContext;

    #[test]
    fn unit_and_package_names_reject_option_injection() {
        for bad in [
            "", "-x", "--now", ".hidden", "a b", "a;b", "a/b", "a$b", "$(x)",
        ] {
            assert!(!valid_unit_name(bad), "{bad}");
            assert!(!valid_package(bad), "{bad}");
        }
        assert!(valid_unit_name("ssh"));
        assert!(valid_unit_name("getty@tty1"));
        assert!(valid_package("libreoffice-writer"));
        assert!(valid_package("g++"));
    }

    #[test]
    fn apt_simulation_lists_only_extra_removals() {
        let sim = "Reading...\nRemv foo [1.0]\nRemv foo-data [1.0]\nRemv meta:amd64 [2]\n";
        assert_eq!(apt_extra_removals(sim, "foo"), vec!["foo-data", "meta"]);
        assert!(apt_extra_removals("Remv foo [1.0]\n", "foo").is_empty());
    }

    #[test]
    fn bad_app_ids_are_refused_before_any_command() {
        for id in ["semprefixo", "xyz:firefox", "dpkg:-rf", "dpkg:a b", "dpkg:"] {
            assert!(
                matches!(
                    remove_package(id),
                    ItemStatus::Failed {
                        kind: FailureKind::PolicyDenied,
                        ..
                    }
                ),
                "{id}"
            );
        }
    }

    #[test]
    fn elevated_delete_only_inside_system_cache_roots() {
        let p = Policy::new(PolicyContext {
            current_user: "ana".into(),
            own_pid: 1,
        });
        for path in [
            "/var/cache/apt/archives/",
            "/var/cache/apt/archives",
            "/etc/passwd",
            "/home/ana/x",
            "/tmp/x",
            "/var/log/syslog",
        ] {
            assert!(
                matches!(
                    delete_system_path(path, &p),
                    ItemStatus::Failed {
                        kind: FailureKind::PolicyDenied,
                        ..
                    }
                ),
                "{path}"
            );
        }
    }

    #[test]
    fn ancestors_check_rejects_world_writable_dirs_and_accepts_system_ones() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("x");
        std::fs::write(&f, "x").unwrap();
        // `/tmp` é gravável por todos: nunca serve de base para o auxiliar elevado.
        assert!(ancestors_are_root_only(&f).is_err());
        if std::path::Path::new("/usr/bin/env").exists() {
            assert!(ancestors_are_root_only(Path::new("/usr/bin/env")).is_ok());
        }
    }
}

//! Aplicativos instalados, lidos das chaves "Uninstall" do registro.

use crate::registry::{Key, Root, View};
use klyn_platform::model::{AppKind, InstalledApp};
use klyn_platform::AppInventory;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

#[derive(Debug, Default)]
pub struct WindowsApps;

fn read_from(root: Root, view: View, tag: &str, out: &mut Vec<InstalledApp>) {
    let Some(base) = Key::open(root, UNINSTALL, view) else {
        return;
    };
    for sub in base.subkeys() {
        let Some(key) = Key::open(root, &format!(r"{UNINSTALL}\{sub}"), view) else {
            continue;
        };
        let Some(name) = key.string("DisplayName") else {
            continue;
        };
        // Atualizações e componentes de sistema não são aplicativos para o usuário.
        if key.dword("SystemComponent") == Some(1) || key.string("ParentKeyName").is_some() {
            continue;
        }
        out.push(InstalledApp {
            id: format!("win32:{tag}|{sub}"),
            kind: AppKind::Win32,
            name,
            version: key.string("DisplayVersion"),
            publisher: key.string("Publisher"),
            install_location: key.string("InstallLocation"),
            // EstimatedSize é informado em KiB pelo instalador; é uma estimativa dele.
            size_bytes: key.dword("EstimatedSize").map(|kib| u64::from(kib) * 1024),
            installed_ms: key
                .string("InstallDate")
                .and_then(|d| parse_install_date(&d)),
        });
    }
}

/// `InstallDate` do registro vem como texto `AAAAMMDD`; qualquer outra forma é ignorada.
fn parse_install_date(raw: &str) -> Option<u64> {
    let d = raw.trim();
    if d.len() != 8 || !d.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    klyn_platform::model::unix_ms_from_ymd(
        d[0..4].parse().ok()?,
        d[4..6].parse().ok()?,
        d[6..8].parse().ok()?,
    )
}

impl AppInventory for WindowsApps {
    fn installed_apps(&self) -> klyn_platform::Result<Vec<InstalledApp>> {
        let mut apps = Vec::new();
        read_from(Root::LocalMachine, View::Wow64Bit64, "lm64", &mut apps);
        read_from(Root::LocalMachine, View::Wow64Bit32, "lm32", &mut apps);
        read_from(Root::CurrentUser, View::Default, "cu", &mut apps);
        apps.extend(crate::msix::msix_apps());
        apps.sort_by_key(|a| a.name.to_lowercase());
        apps.dedup_by(|a, b| a.name == b.name && a.version == b.version);
        Ok(apps)
    }
}

fn entry_for(app_id: &str) -> Option<(Root, View, String)> {
    let rest = app_id.strip_prefix("win32:")?;
    let (tag, sub) = rest.split_once('|')?;
    if sub.is_empty() || sub.contains(['\\', '/']) {
        return None;
    }
    let (root, view) = match tag {
        "lm64" => (Root::LocalMachine, View::Wow64Bit64),
        "lm32" => (Root::LocalMachine, View::Wow64Bit32),
        "cu" => (Root::CurrentUser, View::Default),
        _ => return None,
    };
    Some((root, view, sub.to_owned()))
}

/// Chama o desinstalador do programa (Win32) ou a remoção de pacote (MSIX), depois de
/// revalidar: o app precisa continuar instalado com o mesmo nome do plano e a política
/// precisa permitir. O Klyn nunca apaga os arquivos do programa por conta própria.
pub fn uninstall_app_safely(
    app_id: &str,
    display_name: &str,
    policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    use klyn_core::plan::{FailureKind, ItemStatus, Operation};
    use klyn_core::policy::Verdict;
    let failed = |kind, detail: &str| ItemStatus::Failed {
        kind,
        detail: Some(detail.to_owned()),
    };
    let op = Operation::UninstallApp {
        app_id: app_id.to_owned(),
        display_name: display_name.to_owned(),
    };
    if let Verdict::Deny(reason) = policy.check(&op) {
        return ItemStatus::Failed {
            kind: FailureKind::PolicyDenied,
            detail: Some(format!("recusado pela política: {reason:?}")),
        };
    }
    if let Some(full_name) = app_id.strip_prefix("msix:") {
        return crate::msix::remove_package(full_name, display_name);
    }
    let Some((root, view, sub)) = entry_for(app_id) else {
        return failed(FailureKind::PolicyDenied, "identificador de app inválido");
    };
    let path = format!(r"{UNINSTALL}\{sub}");
    let Some(key) = Key::open(root, &path, view) else {
        return ItemStatus::Skipped;
    };
    if key.string("DisplayName").as_deref() != Some(display_name) {
        return failed(
            FailureKind::TargetChanged,
            "o programa mudou desde a pré-visualização; nada foi desinstalado",
        );
    }
    let Some(line) = key.string("UninstallString") else {
        return failed(
            FailureKind::Other,
            "este programa não informa um desinstalador",
        );
    };
    drop(key);
    let Some((exe, args)) = klyn_platform::split_command_line(&line) else {
        return failed(FailureKind::Other, "comando de desinstalação ilegível");
    };
    let args = msi_uninstall_args(&exe, &args);
    run_uninstaller(&exe, &args, root, view, &path)
}

/// Muitos programas MSI registram `MsiExec.exe /I{GUID}`, que abre o assistente de reparo ou
/// modificação. O Windows troca por `/X` (desinstalar) ao usar Programas e Recursos; o Klyn faz o mesmo.
fn msi_uninstall_args(exe: &str, args: &str) -> String {
    let name = exe
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe)
        .to_ascii_lowercase();
    if name != "msiexec.exe" && name != "msiexec" {
        return args.to_owned();
    }
    let trimmed = args.trim_start();
    match trimmed
        .strip_prefix("/I")
        .or_else(|| trimmed.strip_prefix("/i"))
    {
        Some(rest) if rest.trim_start().starts_with('{') => format!("/X{rest}"),
        _ => args.to_owned(),
    }
}

fn run_uninstaller(
    exe: &str,
    args: &str,
    root: Root,
    view: View,
    path: &str,
) -> klyn_core::plan::ItemStatus {
    use klyn_core::plan::{FailureKind, ItemStatus};
    use std::os::windows::process::CommandExt;
    // O desinstalador é do próprio programa e mostra a própria janela; ele pede UAC se precisar.
    let mut child = match std::process::Command::new(exe).raw_arg(args).spawn() {
        Ok(c) => c,
        Err(e) => {
            return ItemStatus::Failed {
                kind: FailureKind::Other,
                detail: Some(format!("não foi possível iniciar o desinstalador: {e}")),
            }
        }
    };
    let exit = child.wait();
    // Alguns desinstaladores relançam uma cópia de si e saem; aguarda a chave sumir.
    for _ in 0..60 {
        if Key::open(root, path, view).is_none() {
            return ItemStatus::Succeeded;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    ItemStatus::Failed {
        kind: FailureKind::Other,
        detail: Some(format!(
            "o desinstalador terminou ({}), mas o programa ainda consta como instalado; talvez tenha sido cancelado",
            exit.map_or_else(|e| e.to_string(), |s| s.to_string())
        )),
    }
}

#[cfg(test)]
mod msi_tests {
    use super::msi_uninstall_args;

    #[test]
    fn msiexec_install_flag_becomes_uninstall() {
        assert_eq!(
            msi_uninstall_args("MsiExec.exe", "/I{ABC-123}"),
            "/X{ABC-123}"
        );
        assert_eq!(
            msi_uninstall_args(r"C:\Windows\System32\msiexec.exe", "/i {ABC} /qb"),
            "/X {ABC} /qb"
        );
    }

    #[test]
    fn other_commands_are_left_alone() {
        assert_eq!(msi_uninstall_args("MsiExec.exe", "/X{ABC}"), "/X{ABC}");
        assert_eq!(msi_uninstall_args("setup.exe", "/I{ABC}"), "/I{ABC}");
        assert_eq!(
            msi_uninstall_args("msiexec.exe", "/I package.msi"),
            "/I package.msi"
        );
    }
}

#[cfg(test)]
mod date_tests {
    use super::parse_install_date;

    #[test]
    fn reads_yyyymmdd_only() {
        assert_eq!(parse_install_date("20000301"), Some(951_868_800_000));
        assert_eq!(parse_install_date("2000-03-01"), None);
        assert_eq!(parse_install_date("20001301"), None);
        assert_eq!(parse_install_date(""), None);
    }
}

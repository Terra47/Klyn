//! Aplicativos instalados, lidos das chaves "Uninstall" do registro.

use crate::registry::{Key, Root, View};
use klyn_platform::model::{AppKind, InstalledApp};
use klyn_platform::AppInventory;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";

#[derive(Debug, Default)]
pub struct WindowsApps;

fn read_from(root: Root, view: View, out: &mut Vec<InstalledApp>) {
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
            kind: AppKind::Win32,
            name,
            version: key.string("DisplayVersion"),
            publisher: key.string("Publisher"),
            install_location: key.string("InstallLocation"),
            // EstimatedSize é informado em KiB pelo instalador; é uma estimativa dele.
            size_bytes: key.dword("EstimatedSize").map(|kib| u64::from(kib) * 1024),
        });
    }
}

impl AppInventory for WindowsApps {
    fn installed_apps(&self) -> klyn_platform::Result<Vec<InstalledApp>> {
        let mut apps = Vec::new();
        read_from(Root::LocalMachine, View::Wow64Bit64, &mut apps);
        read_from(Root::LocalMachine, View::Wow64Bit32, &mut apps);
        read_from(Root::CurrentUser, View::Default, &mut apps);
        apps.extend(crate::msix::msix_apps());
        apps.sort_by_key(|a| a.name.to_lowercase());
        apps.dedup_by(|a, b| a.name == b.name && a.version == b.version);
        Ok(apps)
    }
}

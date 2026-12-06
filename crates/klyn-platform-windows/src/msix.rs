//! Apps empacotados (MSIX/Store) do usuário atual, via `PackageManager`.
//! Pacotes do sistema, frameworks e pacotes de recursos não são aplicativos para o usuário.

use klyn_platform::model::{AppKind, InstalledApp};
use windows::core::HSTRING;
use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::PackageManager;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};

struct WinRtGuard;

impl WinRtGuard {
    fn new() -> Option<Self> {
        // SAFETY: inicializa o Windows Runtime na thread atual; o par RoUninitialize está em
        // Drop. Retorna erro (RPC_E_CHANGED_MODE) se a thread já usa outro modelo, e então
        // não criamos o guard.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
            .is_ok()
            .then_some(Self)
    }
}

impl Drop for WinRtGuard {
    fn drop(&mut self) {
        // SAFETY: um RoUninitialize para cada RoInitialize bem-sucedido nesta thread.
        unsafe { RoUninitialize() };
    }
}

fn to_app(pkg: &Package) -> Option<InstalledApp> {
    let id = pkg.Id().ok()?;
    if pkg.IsFramework().unwrap_or(false)
        || pkg.IsResourcePackage().unwrap_or(false)
        || pkg.SignatureKind().ok()? == PackageSignatureKind::System
    {
        return None;
    }
    let name = pkg
        .DisplayName()
        .ok()
        .map(|n| n.to_string())
        .filter(|n| !n.is_empty())
        .or_else(|| id.Name().ok().map(|n| n.to_string()))?;
    let v = id.Version().ok();
    let location = pkg.InstalledPath().ok().map(|p| p.to_string());
    Some(InstalledApp {
        kind: AppKind::Msix,
        name,
        version: v.map(|v| format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision)),
        publisher: pkg
            .PublisherDisplayName()
            .ok()
            .map(|p| p.to_string())
            .filter(|p| !p.is_empty()),
        install_location: location,
        size_bytes: None,
    })
}

/// Lista os pacotes do usuário atual. Vazio se o gerenciador de pacotes não responder.
pub fn msix_apps() -> Vec<InstalledApp> {
    std::thread::spawn(|| {
        let _lock = crate::com::lock();
        let Some(_rt) = WinRtGuard::new() else {
            return Vec::new();
        };
        let Ok(manager) = PackageManager::new() else {
            return Vec::new();
        };
        // SID vazio = usuário atual; não exige administrador.
        let Ok(packages) = manager.FindPackagesByUserSecurityId(&HSTRING::new()) else {
            return Vec::new();
        };
        packages.into_iter().filter_map(|p| to_app(&p)).collect()
    })
    .join()
    .unwrap_or_default()
}

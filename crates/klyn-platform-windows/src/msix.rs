//! Apps empacotados (MSIX/Store) do usuário atual, via `PackageManager`.
//! Pacotes do sistema, frameworks e pacotes de recursos não são aplicativos para o usuário.

use klyn_core::plan::{FailureKind, ItemStatus};
use klyn_platform::model::{AppKind, InstalledApp};
use windows::core::HSTRING;
use windows::ApplicationModel::{Package, PackageSignatureKind};
use windows::Management::Deployment::{PackageManager, RemovalOptions};
use windows::Win32::Foundation::E_ACCESSDENIED;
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
        id: format!("msix:{}", id.FullName().ok()?),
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
        installed_ms: pkg.InstalledDate().ok().and_then(|d| {
            // DateTime do Windows: intervalos de 100 ns desde 1601-01-01 UTC.
            let ms = d.UniversalTime / 10_000 - 11_644_473_600_000;
            u64::try_from(ms).ok()
        }),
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

/// Remove o pacote do usuário atual. Revalida: o pacote precisa continuar instalado com o
/// mesmo nome mostrado no plano.
pub fn remove_package(full_name: &str, display_name: &str) -> ItemStatus {
    let fail = |kind, detail: String| ItemStatus::Failed {
        kind,
        detail: Some(detail),
    };
    let wanted = format!("msix:{full_name}");
    match msix_apps().into_iter().find(|a| a.id == wanted) {
        None => return ItemStatus::Skipped,
        Some(a) if a.name != display_name => {
            return fail(
                FailureKind::TargetChanged,
                "o pacote mudou desde a pré-visualização; nada foi removido".into(),
            )
        }
        Some(_) => {}
    }
    let name = HSTRING::from(full_name);
    std::thread::spawn(move || {
        let _lock = crate::com::lock();
        let Some(_rt) = WinRtGuard::new() else {
            return fail(FailureKind::Other, "Windows Runtime indisponível".into());
        };
        let manager = match PackageManager::new() {
            Ok(m) => m,
            Err(e) => return fail(FailureKind::Other, format!("PackageManager: {e}")),
        };
        // Remove só para o usuário atual (sem a opção de remover para todos).
        let op = match manager.RemovePackageWithOptionsAsync(&name, RemovalOptions::None) {
            Ok(op) => op,
            Err(e) => return fail(FailureKind::Other, format!("RemovePackage: {e}")),
        };
        match op.join() {
            Ok(result) => {
                let code = result.ExtendedErrorCode().map(|c| c.0).unwrap_or(0);
                if code == 0 {
                    ItemStatus::Succeeded
                } else {
                    let msg = result
                        .ErrorText()
                        .map(|t| t.to_string())
                        .unwrap_or_default();
                    fail(
                        FailureKind::Other,
                        format!("o Windows recusou: {msg} ({code:#x})"),
                    )
                }
            }
            Err(e) if e.code() == E_ACCESSDENIED => {
                fail(FailureKind::AccessDenied, "o Windows negou o acesso".into())
            }
            Err(e) => fail(FailureKind::Other, format!("remoção falhou: {e}")),
        }
    })
    .join()
    .unwrap_or_else(|_| {
        fail(
            FailureKind::Other,
            "falha interna ao remover o pacote".into(),
        )
    })
}

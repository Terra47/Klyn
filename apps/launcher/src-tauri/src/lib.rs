//! Launcher do Klyn: consulta o feed, instala e atualiza o aplicativo, confere a integridade e
//! o abre. Toda a rede passa pela crate `klyn-distribution`; a janela web não faz requisições.

use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, TryLockError};

use klyn_distribution::download::fetch_feed;
use klyn_distribution::install::{self, CheckResult, InstallEvent, InstallOptions, InstallOutcome};
use klyn_distribution::integrity::{self, IntegrityReport};
use klyn_distribution::paths::Layout;
use klyn_distribution::process::SystemProcess;
use klyn_distribution::shortcuts::{self, Place};
use klyn_distribution::{feed, launch, DistError};
use tauri::ipc::Channel;

const FEED_MAX_BYTES: u64 = 256 * 1024;
const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Impede duas operações que mexem em `app\` ao mesmo tempo.
static BUSY: Mutex<()> = Mutex::new(());

fn exclusive<T>(job: impl FnOnce() -> Result<T, DistError>) -> Result<T, String> {
    let _guard = match BUSY.try_lock() {
        Ok(g) => g,
        Err(TryLockError::Poisoned(p)) => p.into_inner(),
        Err(TryLockError::WouldBlock) => {
            return Err("outra operação do launcher ainda está em andamento".into())
        }
    };
    job().map_err(|e| e.to_string())
}

async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
}

fn load_feed() -> Result<feed::Feed, DistError> {
    fetch_feed(&feed::feed_url(), FEED_MAX_BYTES)
}

#[tauri::command]
async fn check_feed() -> Result<CheckResult, String> {
    blocking(|| {
        let feed = load_feed().map_err(|e| e.to_string())?;
        let layout = Layout::user().map_err(|e| e.to_string())?;
        install::check(&layout, &feed, LAUNCHER_VERSION).map_err(|e| e.to_string())
    })
    .await
}

/// Instala ou atualiza. `force` reinstala a versão atual (reparo). O progresso chega em
/// `on_event` como `{ event: "stage", stage }` e `{ event: "progress", received, total,
/// percent, speedMbps }`.
#[tauri::command]
async fn install_or_update(
    on_event: Channel<InstallEvent>,
    force: Option<bool>,
) -> Result<InstallOutcome, String> {
    blocking(move || {
        exclusive(|| {
            let feed = load_feed()?;
            let layout = Layout::user()?;
            let options = InstallOptions {
                force: force.unwrap_or(false),
                ..InstallOptions::default()
            };
            install::install_or_update(
                &layout,
                &feed,
                LAUNCHER_VERSION,
                &SystemProcess,
                options,
                &mut |event| {
                    let _ = on_event.send(event);
                },
            )
        })
    })
    .await
}

#[tauri::command]
async fn verify_integrity() -> Result<IntegrityReport, String> {
    blocking(|| exclusive(|| integrity::verify(&Layout::user()?))).await
}

#[tauri::command]
fn launch_app() -> Result<(), String> {
    Layout::user()
        .and_then(|layout| launch::launch(&layout))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_install_dir() -> Result<(), String> {
    let layout = Layout::user().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(layout.root()).map_err(|e| e.to_string())?;
    open_folder(layout.root()).map_err(|e| format!("não foi possível abrir a pasta: {e}"))
}

#[cfg(windows)]
fn open_folder(path: &Path) -> std::io::Result<()> {
    Command::new("explorer.exe").arg(path).spawn().map(|_| ())
}

#[cfg(not(windows))]
fn open_folder(path: &Path) -> std::io::Result<()> {
    Command::new("xdg-open").arg(path).spawn().map(|_| ())
}

/// Cria os atalhos pedidos apontando para este launcher.
#[tauri::command]
async fn create_shortcuts(desktop: bool, start_menu: bool) -> Result<(), String> {
    blocking(move || {
        let target = std::env::current_exe().map_err(|e| e.to_string())?;
        if desktop {
            shortcuts::create(Place::Desktop, &target).map_err(|e| e.to_string())?;
        }
        if start_menu {
            shortcuts::create(Place::StartMenu, &target).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
async fn remove_shortcuts() -> Result<(), String> {
    blocking(|| {
        shortcuts::remove(Place::Desktop).map_err(|e| e.to_string())?;
        shortcuts::remove(Place::StartMenu).map_err(|e| e.to_string())
    })
    .await
}

/// Fecha o Klyn se estiver aberto, apaga `app\`, `temp\` e os arquivos de controle, e remove
/// os atalhos.
#[tauri::command]
async fn uninstall_app() -> Result<(), String> {
    blocking(|| {
        exclusive(|| {
            install::uninstall(&Layout::user()?, &SystemProcess, InstallOptions::default())
        })?;
        for place in [Place::Desktop, Place::StartMenu] {
            let _ = shortcuts::remove(place);
        }
        Ok(())
    })
    .await
}

pub fn run() {
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            check_feed,
            install_or_update,
            verify_integrity,
            launch_app,
            open_install_dir,
            create_shortcuts,
            remove_shortcuts,
            uninstall_app
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("falha ao iniciar o launcher: {e}");
        std::process::exit(1);
    }
}

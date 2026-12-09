//! Launcher do Klyn: consulta o feed, baixa e instala a versão mais recente e abre o aplicativo.
//! Toda a rede passa pela crate `klyn-distribution`.

use std::path::PathBuf;
use std::process::Command;

use klyn_distribution::{download, feed, install, paths, DistError};
use serde::Serialize;
use tauri::ipc::Channel;

/// Endereço do feed. Fica fixo no binário: o launcher não aceita outro destino.
const FEED_URL: &str = "https://raw.githubusercontent.com/Terra47/Klyn/main/feed.json";
const FEED_MAX_BYTES: u64 = 256 * 1024;
const CURRENT_FILE: &str = "current.txt";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateStatus {
    installed: Option<String>,
    latest: String,
    update_available: bool,
    launcher_supported: bool,
    news: Vec<feed::NewsItem>,
}

#[derive(Serialize, Clone)]
struct Progress {
    received: u64,
    total: u64,
}

fn installed_version(install: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(install.join(CURRENT_FILE)).ok()?;
    let v = text.trim().to_string();
    feed::parse_version(&v).ok()?;
    paths::version_dir(install, &v).is_dir().then_some(v)
}

fn app_binary(install: &std::path::Path, version: &str) -> PathBuf {
    let name = if cfg!(windows) {
        "klyn-desktop.exe"
    } else {
        "klyn-desktop"
    };
    paths::version_dir(install, version).join(name)
}

fn status() -> Result<(feed::Feed, UpdateStatus), DistError> {
    let feed = download::fetch_feed(FEED_URL, FEED_MAX_BYTES)?;
    let install = paths::install_dir()?;
    let installed = installed_version(&install);
    let update_available = match &installed {
        Some(v) => feed::is_newer(v, &feed.latest_version)?,
        None => true,
    };
    let launcher_supported = feed::launcher_supported(env!("CARGO_PKG_VERSION"), &feed)?;
    let st = UpdateStatus {
        installed,
        latest: feed.latest_version.clone(),
        update_available,
        launcher_supported,
        news: feed.news.clone(),
    };
    Ok((feed, st))
}

#[tauri::command]
async fn check_update() -> Result<UpdateStatus, String> {
    tauri::async_runtime::spawn_blocking(|| status().map(|(_, s)| s))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_latest(on_progress: Channel<Progress>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<(), DistError> {
        let (feed, st) = status()?;
        if !st.launcher_supported {
            return Err(DistError::Feed("o launcher está desatualizado".into()));
        }
        let install_dir = paths::install_dir()?;
        let downloads = install_dir.join("downloads");
        std::fs::create_dir_all(&downloads).map_err(|e| DistError::io(&downloads, e))?;
        let archive = downloads.join(format!("klyn-{}.zip", feed.latest_version));
        download::download_package(&feed.download, &archive, &mut |received, total| {
            let _ = on_progress.send(Progress { received, total });
        })?;
        install::install_version(&archive, &install_dir, &feed.latest_version)?;
        let current = install_dir.join(CURRENT_FILE);
        std::fs::write(&current, &feed.latest_version).map_err(|e| DistError::io(&current, e))?;
        let _ = std::fs::remove_file(&archive);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn launch_app() -> Result<(), String> {
    let install = paths::install_dir().map_err(|e| e.to_string())?;
    let version = installed_version(&install).ok_or("o Klyn ainda não está instalado")?;
    let exe = app_binary(&install, &version);
    Command::new(&exe)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não foi possível abrir {}: {e}", exe.display()))
}

pub fn run() {
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            check_update,
            install_latest,
            launch_app
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("falha ao iniciar o launcher: {e}");
        std::process::exit(1);
    }
}

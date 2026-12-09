//! Launcher do Klyn: consulta o feed, baixa e instala a versão mais recente e abre o aplicativo.
//! Toda a rede passa pela crate `klyn-distribution`.

use std::process::Command;

use klyn_distribution::{download, feed, install, integration, paths, state, DistError};
use serde::Serialize;
use tauri::ipc::Channel;

/// Endereço do feed. Fica fixo no binário: o launcher não aceita outro destino.
const FEED_URL: &str = "https://raw.githubusercontent.com/Terra47/Klyn/main/feed.json";
const FEED_MAX_BYTES: u64 = 256 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateStatus {
    installed: Option<String>,
    latest: String,
    update_available: bool,
    launcher_supported: bool,
    /// Plataforma deste computador, por exemplo `linux-x86_64`, ou o sistema e a arquitetura
    /// se não houver suporte.
    platform: String,
    /// Preenchido quando não há pacote para esta plataforma. Instalar e atualizar ficam
    /// indisponíveis, mas abrir o que já está instalado continua funcionando.
    platform_notice: Option<String>,
    news: Vec<feed::NewsItem>,
}

#[derive(Serialize, Clone)]
struct Progress {
    received: u64,
    total: u64,
}

fn status() -> Result<(feed::Feed, UpdateStatus), DistError> {
    let feed = download::fetch_feed(FEED_URL, FEED_MAX_BYTES)?;
    let install = paths::install_dir()?;
    let installed = state::read_state(&install).map(|s| s.version);
    let (platform, platform_notice) = match feed.current_target() {
        Ok((key, _)) => (key.to_string(), None),
        Err(e) => (
            format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            Some(e.to_string()),
        ),
    };
    let update_available = platform_notice.is_none()
        && match &installed {
            Some(v) => feed::is_newer(v, &feed.latest_version)?,
            None => true,
        };
    let launcher_supported = feed::launcher_supported(env!("CARGO_PKG_VERSION"), &feed)?;
    let st = UpdateStatus {
        installed,
        latest: feed.latest_version.clone(),
        update_available,
        launcher_supported,
        platform,
        platform_notice,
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
        let (key, target) = feed.current_target()?;
        let install_dir = paths::install_dir()?;
        let downloads = paths::downloads_dir(&install_dir);
        std::fs::create_dir_all(&downloads).map_err(|e| DistError::io(&downloads, e))?;
        let archive = downloads.join(format!("klyn-{}-{key}.zip", feed.latest_version));
        download::download_package(target, &archive, &mut |received, total| {
            let _ = on_progress.send(Progress { received, total });
        })?;
        let exe = install::install_app(&archive, &install_dir, &target.executable)?;
        state::write_state(
            &install_dir,
            &state::State {
                version: feed.latest_version.clone(),
                target: key.to_string(),
                executable: target.executable.clone(),
            },
        )?;
        let _ = std::fs::remove_file(&archive);
        // Atalhos são um conforto: se falharem, a instalação continua valendo.
        let _ = integration::create_shortcuts(&exe);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn launch_app() -> Result<(), String> {
    let install = paths::install_dir().map_err(|e| e.to_string())?;
    let st = state::read_state(&install).ok_or("o Klyn ainda não está instalado")?;
    let exe = paths::app_dir(&install).join(&st.executable);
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

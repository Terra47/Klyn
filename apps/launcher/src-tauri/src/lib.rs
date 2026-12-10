//! Launcher do Klyn: consulta o feed, baixa e instala a versão mais recente e abre o aplicativo.
//! Toda a rede passa pela crate `klyn-distribution`.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use klyn_distribution::integrity::{self, Integrity};
use klyn_distribution::settings::{self, OpenBehavior, Settings};
use klyn_distribution::{
    download, feed, install, integration, paths, process, state, uninstall, DistError,
};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

/// Endereço do feed. Fica fixo no binário: o launcher não aceita outro destino.
const FEED_URL: &str = "https://raw.githubusercontent.com/Terra47/Klyn/main/feed.json";
const FEED_MAX_BYTES: u64 = 256 * 1024;

/// Pedido de cancelamento da instalação em andamento.
static CANCEL: AtomicBool = AtomicBool::new(false);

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
    /// Tamanho do pacote desta plataforma, em bytes, quando existe build.
    package_bytes: Option<u64>,
    news: Vec<feed::NewsItem>,
}

/// Etapa da instalação: `download`, `verify` (SHA-256) ou `extract`.
#[derive(Serialize, Clone)]
struct Progress {
    stage: &'static str,
    received: u64,
    total: u64,
}

/// Erro devolvido ao frontend. `kind` deixa a interface escolher o aviso certo.
#[derive(Serialize)]
struct CmdError {
    /// `hash`, `network`, `cancelled` ou `other`.
    kind: &'static str,
    message: String,
}

impl From<DistError> for CmdError {
    fn from(e: DistError) -> Self {
        let kind = match e {
            DistError::HashMismatch | DistError::SizeMismatch { .. } => "hash",
            DistError::Network(_) => "network",
            DistError::Cancelled => "cancelled",
            _ => "other",
        };
        CmdError {
            kind,
            message: e.to_string(),
        }
    }
}

impl From<String> for CmdError {
    fn from(message: String) -> Self {
        CmdError {
            kind: "other",
            message,
        }
    }
}

/// Última consulta bem-sucedida ao feed, guardada para o modo sem conexão.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cache {
    latest: String,
    checked_at: u64,
    news: Vec<feed::NewsItem>,
}

/// O que o launcher sabe sem rede: instalação, plataforma e a última consulta.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LocalStatus {
    installed: Option<String>,
    platform: String,
    install_dir: String,
    cache: Option<Cache>,
}

fn cache_path(install: &std::path::Path) -> std::path::PathBuf {
    install.join("feed-cache.json")
}

fn save_cache(install: &std::path::Path, feed: &feed::Feed) {
    let checked_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache = Cache {
        latest: feed.latest_version.clone(),
        checked_at,
        news: feed.news.clone(),
    };
    // Cache é conforto: se não gravar, o modo sem conexão só mostra menos.
    if let Ok(json) = serde_json::to_string(&cache) {
        let _ = std::fs::create_dir_all(install);
        let _ = std::fs::write(cache_path(install), json);
    }
}

fn platform_key() -> String {
    feed::target_key()
        .map(str::to_string)
        .unwrap_or_else(|| format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH))
}

fn status() -> Result<(feed::Feed, UpdateStatus), DistError> {
    let feed = download::fetch_feed(
        &feed::resolve_feed_url(FEED_URL, std::env::var("KLYN_FEED_URL").ok().as_deref()),
        FEED_MAX_BYTES,
    )?;
    let install = paths::install_dir()?;
    save_cache(&install, &feed);
    let installed = state::read_state(&install).map(|s| s.version);
    let (platform, platform_notice, package_bytes) = match feed.current_target() {
        Ok((key, t)) => (key.to_string(), None, Some(t.size_bytes)),
        Err(e) => (platform_key(), Some(e.to_string()), None),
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
        package_bytes,
        news: feed.news.clone(),
    };
    Ok((feed, st))
}

#[tauri::command]
async fn check_update() -> Result<UpdateStatus, CmdError> {
    tauri::async_runtime::spawn_blocking(|| status().map(|(_, s)| s))
        .await
        .map_err(|e| CmdError::from(e.to_string()))?
        .map_err(CmdError::from)
}

/// Dados locais, sem rede. Alimenta a tela quando o feed não responde.
#[tauri::command]
fn local_status() -> Result<LocalStatus, CmdError> {
    let install = paths::install_dir()?;
    let installed = state::read_state(&install).map(|s| s.version);
    let cache = std::fs::read_to_string(cache_path(&install))
        .ok()
        .and_then(|t| serde_json::from_str::<Cache>(&t).ok());
    Ok(LocalStatus {
        installed,
        platform: platform_key(),
        install_dir: paths::app_dir(&install).display().to_string(),
        cache,
    })
}

#[tauri::command]
async fn install_latest(on_progress: Channel<Progress>) -> Result<(), CmdError> {
    tauri::async_runtime::spawn_blocking(move || -> Result<(), DistError> {
        CANCEL.store(false, Ordering::Relaxed);
        let (feed, st) = status()?;
        if !st.launcher_supported {
            return Err(DistError::Feed("o launcher está desatualizado".into()));
        }
        let (key, target) = feed.current_target()?;
        let install_dir = paths::install_dir()?;
        let downloads = paths::downloads_dir(&install_dir);
        std::fs::create_dir_all(&downloads).map_err(|e| DistError::io(&downloads, e))?;
        let archive = downloads.join(format!("klyn-{}-{key}.zip", feed.latest_version));
        let send = |stage: &'static str, received: u64, total: u64| {
            let _ = on_progress.send(Progress {
                stage,
                received,
                total,
            });
        };
        let mut verifying = false;
        download::download_package_cancellable(
            target,
            &archive,
            &mut |received, total| {
                // O SHA-256 é calculado durante o download e conferido ao fim do último bloco.
                if total > 0 && received >= total && !verifying {
                    verifying = true;
                    send("verify", received, total);
                } else if !verifying {
                    send("download", received, total);
                }
            },
            &CANCEL,
        )?;
        send("extract", 0, 0);
        // Fecha o Klyn aberto sem forçar; se não fechar, a instalação para e nada muda.
        process::ensure_closed(
            &target.executable,
            &paths::app_dir(&install_dir),
            std::time::Duration::from_secs(15),
        )?;
        let exe = install::install_app(&archive, &install_dir, &target.executable)?;
        state::write_state(
            &install_dir,
            &state::State {
                version: feed.latest_version.clone(),
                target: key.to_string(),
                executable: target.executable.clone(),
                exe_sha256: integrity::hash_file(&exe).ok(),
            },
        )?;
        integrity::write_manifest(&install_dir)?;
        let _ = std::fs::remove_file(&archive);
        // Atalhos são um conforto: se falharem, a instalação continua valendo.
        let _ = integration::create_shortcuts(&exe);
        Ok(())
    })
    .await
    .map_err(|e| CmdError::from(e.to_string()))?
    .map_err(CmdError::from)
}

/// Cancela a instalação em andamento. Nada é alterado: a troca só acontece depois da verificação.
#[tauri::command]
fn cancel_install() {
    CANCEL.store(true, Ordering::Relaxed);
}

/// Resultado de "Verificar arquivos".
#[derive(Serialize)]
struct Verification {
    /// `intact`, `present-no-record`, `changed` ou `missing`.
    result: &'static str,
}

#[tauri::command]
async fn verify_files() -> Result<Verification, CmdError> {
    tauri::async_runtime::spawn_blocking(|| -> Result<Verification, DistError> {
        let install = paths::install_dir()?;
        let Some(st) = state::read_state(&install) else {
            return Ok(Verification { result: "missing" });
        };
        let result = match integrity::verify_install(&install, &st)? {
            Integrity::Intact => "intact",
            Integrity::PresentNoRecord => "present-no-record",
            Integrity::Changed => "changed",
            Integrity::Missing => "missing",
        };
        Ok(Verification { result })
    })
    .await
    .map_err(|e| CmdError::from(e.to_string()))?
    .map_err(CmdError::from)
}

/// Abre a pasta da instalação no gerenciador de arquivos. O caminho vem só do launcher,
/// nunca do frontend.
#[tauri::command]
fn open_install_dir() -> Result<(), CmdError> {
    let install = paths::install_dir()?;
    let dir = paths::app_dir(&install);
    let dir = if dir.is_dir() { dir } else { install };
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener)
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| CmdError::from(format!("não foi possível abrir {}: {e}", dir.display())))
}

/// Preferências do launcher.
#[tauri::command]
fn get_settings() -> Result<Settings, CmdError> {
    let install = paths::install_dir()?;
    Ok(settings::read_settings(&install))
}

#[tauri::command]
fn set_open_behavior(behavior: OpenBehavior) -> Result<Settings, CmdError> {
    let install = paths::install_dir()?;
    let mut current = settings::read_settings(&install);
    current.open_behavior = behavior;
    settings::write_settings(&install, &current)?;
    Ok(current)
}

/// Cria os atalhos do Klyn instalado (Área de Trabalho e Menu Iniciar no Windows,
/// entrada `.desktop` no Linux). Tudo no perfil do usuário.
#[tauri::command]
fn create_shortcuts() -> Result<(), CmdError> {
    let install = paths::install_dir()?;
    let st = state::read_state(&install)
        .ok_or_else(|| CmdError::from("o Klyn ainda não está instalado".to_string()))?;
    let exe = paths::app_dir(&install).join(&st.executable);
    integration::create_shortcuts(&exe)?;
    Ok(())
}

/// Remove o Klyn instalado e os arquivos do launcher, só dentro da pasta de dados do usuário.
#[tauri::command]
async fn uninstall_klyn() -> Result<usize, CmdError> {
    tauri::async_runtime::spawn_blocking(|| -> Result<usize, DistError> {
        let install = paths::install_dir()?;
        uninstall::uninstall(&install)
    })
    .await
    .map_err(|e| CmdError::from(e.to_string()))?
    .map_err(CmdError::from)
}

#[tauri::command]
fn launch_app() -> Result<(), CmdError> {
    let install = paths::install_dir()?;
    let st = state::read_state(&install)
        .ok_or_else(|| CmdError::from("o Klyn ainda não está instalado".to_string()))?;
    let exe = paths::app_dir(&install).join(&st.executable);
    Command::new(&exe)
        .spawn()
        .map(|_| ())
        .map_err(|e| CmdError::from(format!("não foi possível abrir {}: {e}", exe.display())))
}

pub fn run() {
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            check_update,
            local_status,
            install_latest,
            cancel_install,
            verify_files,
            open_install_dir,
            launch_app,
            get_settings,
            set_open_behavior,
            create_shortcuts,
            uninstall_klyn
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("falha ao iniciar o launcher: {e}");
        std::process::exit(1);
    }
}

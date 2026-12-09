//! Instalação e atualização: baixa para `temp\`, extrai em uma pasta de preparo e troca `app\`
//! por renomeação, de modo que uma falha no meio nunca deixa uma versão pela metade.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::download::{download_package, DownloadProgress};
use crate::extract::{extract_zip, Limits};
use crate::feed::{self, Feed, NewsItem};
use crate::paths::Layout;
use crate::process::{close_and_wait, AppProcess, APP_EXECUTABLES};
use crate::state::{self, State};
use crate::{integrity, DistError};

/// Resultado de `check`, mostrado pelo launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub installed: Option<String>,
    pub latest: String,
    pub update_available: bool,
    pub launcher_supported: bool,
    pub min_launcher_version: String,
    pub news: Vec<NewsItem>,
}

pub fn check(
    layout: &Layout,
    feed: &Feed,
    launcher_version: &str,
) -> Result<CheckResult, DistError> {
    let installed = state::installed_version(layout);
    let update_available = match &installed {
        Some(v) => feed::is_newer(v, &feed.latest_version)?,
        None => true,
    };
    Ok(CheckResult {
        installed,
        latest: feed.latest_version.clone(),
        update_available,
        launcher_supported: feed::launcher_supported(launcher_version, feed)?,
        min_launcher_version: feed.min_launcher_version.clone(),
        news: feed.news.clone(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Downloading,
    Closing,
    Extracting,
    Finalizing,
}

/// Eventos enviados ao launcher durante `install_or_update`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum InstallEvent {
    Stage { stage: Stage },
    Progress(DownloadProgress),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum InstallOutcome {
    Installed { version: String },
    AlreadyCurrent { version: String },
}

#[derive(Debug, Clone, Copy)]
pub struct InstallOptions {
    /// Reinstala mesmo que a versão já seja a mais recente (reparo).
    pub force: bool,
    pub close_timeout: Duration,
    pub close_poll: Duration,
}

impl Default for InstallOptions {
    fn default() -> Self {
        InstallOptions {
            force: false,
            close_timeout: Duration::from_secs(15),
            close_poll: Duration::from_millis(250),
        }
    }
}

/// Instala ou atualiza para a versão do feed. Se a versão instalada já é a mais recente e
/// `force` não foi pedido, não baixa nada.
pub fn install_or_update(
    layout: &Layout,
    feed: &Feed,
    launcher_version: &str,
    process: &dyn AppProcess,
    options: InstallOptions,
    on_event: &mut dyn FnMut(InstallEvent),
) -> Result<InstallOutcome, DistError> {
    if !feed::launcher_supported(launcher_version, feed)? {
        return Err(DistError::LauncherOutdated(
            feed.min_launcher_version.clone(),
        ));
    }
    let version = feed::parse_version(&feed.latest_version)?.to_string();
    recover(layout);
    if !options.force && state::installed_version(layout).as_deref() == Some(version.as_str()) {
        return Ok(InstallOutcome::AlreadyCurrent { version });
    }
    let temp = layout.temp();
    fs::create_dir_all(&temp).map_err(|e| DistError::io(&temp, e))?;
    let archive = temp.join(format!("klyn-{version}.zip"));
    on_event(InstallEvent::Stage {
        stage: Stage::Downloading,
    });
    let downloaded = download_package(&feed.download, &archive, &mut |p| {
        on_event(InstallEvent::Progress(*p));
    });
    if let Err(e) = downloaded {
        clear_temp(layout);
        return Err(e);
    }
    apply_package(layout, &archive, &version, process, options, on_event)
}

/// Passos depois do download: fechar o aplicativo, extrair, trocar `app\` e registrar. O
/// pacote em `archive` já deve ter sido conferido.
pub fn apply_package(
    layout: &Layout,
    archive: &Path,
    version: &str,
    process: &dyn AppProcess,
    options: InstallOptions,
    on_event: &mut dyn FnMut(InstallEvent),
) -> Result<InstallOutcome, DistError> {
    let result = apply_inner(layout, archive, version, process, options, on_event);
    clear_temp(layout);
    result
}

fn apply_inner(
    layout: &Layout,
    archive: &Path,
    version: &str,
    process: &dyn AppProcess,
    options: InstallOptions,
    on_event: &mut dyn FnMut(InstallEvent),
) -> Result<InstallOutcome, DistError> {
    on_event(InstallEvent::Stage {
        stage: Stage::Closing,
    });
    ensure_closed(process, options)?;

    on_event(InstallEvent::Stage {
        stage: Stage::Extracting,
    });
    let staging = layout.temp().join("staging");
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|e| DistError::io(&staging, e))?;
    }
    extract_zip(archive, &staging, Limits::default())?;
    if find_executable(&staging).is_none() {
        return Err(DistError::Archive(format!(
            "o pacote não contém {}",
            APP_EXECUTABLES[0]
        )));
    }

    on_event(InstallEvent::Stage {
        stage: Stage::Finalizing,
    });
    ensure_closed(process, options)?;
    swap_app(layout, &staging)?;
    integrity::write_manifest(layout)?;
    state::save(layout, &State::now(version))?;
    Ok(InstallOutcome::Installed {
        version: version.to_string(),
    })
}

fn ensure_closed(process: &dyn AppProcess, options: InstallOptions) -> Result<(), DistError> {
    if close_and_wait(process, options.close_timeout, options.close_poll) {
        Ok(())
    } else {
        Err(DistError::AppRunning)
    }
}

/// Troca `app\` pela pasta de preparo. A versão anterior vira `app.old` até a nova estar no
/// lugar e volta se a troca falhar. No Windows, arquivo em uso impede a renomeação.
fn swap_app(layout: &Layout, staging: &Path) -> Result<(), DistError> {
    let app = layout.app();
    let old = layout.previous_app();
    if old.exists() {
        fs::remove_dir_all(&old).map_err(|e| DistError::io(&old, e))?;
    }
    let had_previous = app.exists();
    if had_previous {
        fs::rename(&app, &old).map_err(|e| in_use_or_io(&app, e))?;
    }
    if let Err(e) = fs::rename(staging, &app) {
        if had_previous {
            let _ = fs::rename(&old, &app);
        }
        return Err(DistError::io(&app, e));
    }
    if had_previous {
        let _ = fs::remove_dir_all(&old);
    }
    Ok(())
}

fn in_use_or_io(path: &Path, e: std::io::Error) -> DistError {
    if e.kind() == ErrorKind::PermissionDenied {
        DistError::AppRunning
    } else {
        DistError::io(path, e)
    }
}

/// Desfaz o que uma queda no meio de uma troca anterior possa ter deixado.
fn recover(layout: &Layout) {
    let (app, old) = (layout.app(), layout.previous_app());
    if old.exists() {
        if app.exists() {
            let _ = fs::remove_dir_all(&old);
        } else {
            let _ = fs::rename(&old, &app);
        }
    }
    clear_temp(layout);
}

pub(crate) fn clear_temp(layout: &Layout) {
    let _ = fs::remove_dir_all(layout.temp());
}

/// Executável do aplicativo dentro de `dir`, se houver.
pub fn find_executable(dir: &Path) -> Option<PathBuf> {
    APP_EXECUTABLES
        .iter()
        .map(|name| dir.join(name))
        .find(|p| p.is_file())
}

/// Remove o aplicativo e os arquivos de controle. Antes, pede que o Klyn feche.
pub fn uninstall(
    layout: &Layout,
    process: &dyn AppProcess,
    options: InstallOptions,
) -> Result<(), DistError> {
    ensure_closed(process, options)?;
    for dir in [layout.app(), layout.previous_app(), layout.temp()] {
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| in_use_or_io(&dir, e))?;
        }
    }
    for file in [layout.state_file(), layout.integrity_file()] {
        if file.exists() {
            fs::remove_file(&file).map_err(|e| DistError::io(&file, e))?;
        }
    }
    let _ = fs::remove_dir(layout.root());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::fake::Fake;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn zip_with(entries: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let mut w = zip::ZipWriter::new(tmp.reopen().unwrap());
        for (n, d) in entries {
            w.start_file(*n, SimpleFileOptions::default()).unwrap();
            w.write_all(d).unwrap();
        }
        w.finish().unwrap();
        tmp
    }

    fn fast() -> InstallOptions {
        InstallOptions {
            force: false,
            close_timeout: Duration::from_millis(20),
            close_poll: Duration::from_millis(1),
        }
    }

    fn exe() -> &'static str {
        APP_EXECUTABLES[0]
    }

    fn apply(
        layout: &Layout,
        zip: &Path,
        v: &str,
        p: &dyn AppProcess,
    ) -> Result<InstallOutcome, DistError> {
        apply_package(layout, zip, v, p, fast(), &mut |_| {})
    }

    #[test]
    fn installs_then_updates_and_records_state_and_integrity() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let idle = Fake::new(false, false);
        let first = zip_with(&[(exe(), b"v1"), ("velho.txt", b"x")]);
        apply(&layout, first.path(), "0.11.0", &idle).unwrap();
        assert_eq!(state::installed_version(&layout).as_deref(), Some("0.11.0"));
        assert!(integrity::verify(&layout).unwrap().ok);

        let second = zip_with(&[(exe(), b"v2")]);
        apply(&layout, second.path(), "0.12.0", &idle).unwrap();
        assert_eq!(fs::read(layout.app().join(exe())).unwrap(), b"v2");
        assert!(!layout.app().join("velho.txt").exists());
        assert!(!layout.previous_app().exists() && !layout.temp().exists());
        assert_eq!(state::installed_version(&layout).as_deref(), Some("0.12.0"));
    }

    #[test]
    fn bad_package_keeps_the_installed_app() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let idle = Fake::new(false, false);
        let ok = zip_with(&[(exe(), b"v1")]);
        apply(&layout, ok.path(), "0.11.0", &idle).unwrap();

        let traversal = zip_with(&[("../fora", b"x")]);
        assert!(apply(&layout, traversal.path(), "0.12.0", &idle).is_err());
        let no_exe = zip_with(&[("leia-me.txt", b"x")]);
        assert!(matches!(
            apply(&layout, no_exe.path(), "0.12.0", &idle),
            Err(DistError::Archive(_))
        ));
        assert_eq!(fs::read(layout.app().join(exe())).unwrap(), b"v1");
        assert_eq!(state::installed_version(&layout).as_deref(), Some("0.11.0"));
        assert!(!layout.temp().exists());
    }

    #[test]
    fn asks_a_running_app_to_close_and_refuses_when_it_will_not() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let z = zip_with(&[(exe(), b"v1")]);

        let polite = Fake::new(true, false);
        apply(&layout, z.path(), "0.11.0", &polite).unwrap();
        assert_eq!(polite.close_requests.get(), 1);

        let stubborn = Fake::new(true, true);
        let z2 = zip_with(&[(exe(), b"v2")]);
        assert!(matches!(
            apply(&layout, z2.path(), "0.12.0", &stubborn),
            Err(DistError::AppRunning)
        ));
        assert_eq!(fs::read(layout.app().join(exe())).unwrap(), b"v1");
    }

    #[test]
    fn recovers_from_an_interrupted_swap() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        fs::create_dir_all(layout.previous_app()).unwrap();
        fs::write(layout.previous_app().join(exe()), b"v1").unwrap();
        recover(&layout);
        assert_eq!(fs::read(layout.app().join(exe())).unwrap(), b"v1");
        assert!(!layout.previous_app().exists());
    }

    #[test]
    fn uninstall_removes_everything_it_created() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Klyn");
        let layout = Layout::new(&root);
        let z = zip_with(&[(exe(), b"v1")]);
        apply(&layout, z.path(), "0.11.0", &Fake::new(false, false)).unwrap();
        uninstall(&layout, &Fake::new(true, false), fast()).unwrap();
        assert!(!root.exists());
        assert!(state::installed_version(&layout).is_none());
    }

    #[test]
    fn check_compares_against_the_installed_version() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        let feed = feed::parse_feed(
            r#"{"latest_version":"0.10.0","min_launcher_version":"0.5.0",
            "download":{"url":"https://e.org/x.zip","sha256":"0000000000000000000000000000000000000000000000000000000000000000","size_bytes":1}}"#,
        )
        .unwrap();
        let none = check(&layout, &feed, "0.5.0").unwrap();
        assert!(none.installed.is_none() && none.update_available && none.launcher_supported);
        let z = zip_with(&[(exe(), b"v")]);
        apply(&layout, z.path(), "0.9.0", &Fake::new(false, false)).unwrap();
        assert!(check(&layout, &feed, "0.5.0").unwrap().update_available);
        let z = zip_with(&[(exe(), b"v")]);
        apply(&layout, z.path(), "0.10.0", &Fake::new(false, false)).unwrap();
        assert!(!check(&layout, &feed, "0.5.0").unwrap().update_available);
        assert!(!check(&layout, &feed, "0.4.0").unwrap().launcher_supported);
    }
}

//! Instalação: extrai em pasta temporária e troca `app/` por renomeação, de modo que uma
//! falha no meio nunca deixa a instalação pela metade.

use std::fs;
use std::path::{Path, PathBuf};

use crate::extract::{extract_zip, Limits};
use crate::paths::app_dir;
use crate::DistError;

/// Instala `archive` em `<install>/app`. Devolve o caminho do executável.
///
/// O pacote precisa conter `executable` na raiz. A instalação anterior só é removida depois
/// de a nova estar completa; se a troca falhar, a anterior é restaurada.
pub fn install_app(archive: &Path, install: &Path, executable: &str) -> Result<PathBuf, DistError> {
    let app = app_dir(install);
    let staging = install.join(".app.staging");
    let backup = install.join(".app.old");
    for leftover in [&staging, &backup] {
        if leftover.exists() {
            fs::remove_dir_all(leftover).map_err(|e| DistError::io(leftover, e))?;
        }
    }
    if let Err(e) = extract_zip(archive, &staging, Limits::default()) {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    let staged_exe = staging.join(executable);
    if !staged_exe.is_file() {
        let _ = fs::remove_dir_all(&staging);
        return Err(DistError::MissingExecutable(executable.to_string()));
    }
    if let Err(e) = make_executable(&staged_exe) {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    let had_previous = app.exists();
    if had_previous {
        if let Err(e) = fs::rename(&app, &backup) {
            // Nada foi trocado: a instalação anterior continua intacta.
            let _ = fs::remove_dir_all(&staging);
            return Err(DistError::app_dir(&app, e));
        }
    }
    if let Err(e) = fs::rename(&staging, &app) {
        if had_previous {
            let _ = fs::rename(&backup, &app);
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(DistError::io(&app, e));
    }
    if had_previous {
        let _ = fs::remove_dir_all(&backup);
    }
    Ok(app.join(executable))
}

/// Dá permissão de execução (`0o755`) ao binário. No Windows não há o que fazer.
pub fn make_executable(path: &Path) -> Result<(), DistError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))
            .map_err(|e| DistError::io(path, e))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn installs_and_replaces_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let first = zip_with(&[("klyn", b"v1"), ("velho.txt", b"x")]);
        let exe = install_app(first.path(), dir.path(), "klyn").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"v1");
        let second = zip_with(&[("klyn", b"v2")]);
        let exe = install_app(second.path(), dir.path(), "klyn").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"v2");
        assert!(!app_dir(dir.path()).join("velho.txt").exists());
        assert!(!dir.path().join(".app.old").exists());
    }

    #[cfg(unix)]
    #[test]
    fn extracted_binary_gets_execute_permission() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let z = zip_with(&[("klyn", b"#!/bin/sh\n")]);
        let exe = install_app(z.path(), dir.path(), "klyn").unwrap();
        let mode = fs::metadata(exe).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[test]
    fn failed_extraction_keeps_the_previous_app_and_leaves_no_staging() {
        let dir = tempfile::tempdir().unwrap();
        let ok = zip_with(&[("klyn", b"v1")]);
        install_app(ok.path(), dir.path(), "klyn").unwrap();
        let bad = zip_with(&[("../fora", b"x")]);
        assert!(install_app(bad.path(), dir.path(), "klyn").is_err());
        assert_eq!(fs::read(app_dir(dir.path()).join("klyn")).unwrap(), b"v1");
        assert!(!dir.path().join(".app.staging").exists());
    }

    #[test]
    fn package_without_the_executable_is_refused_and_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let ok = zip_with(&[("klyn", b"v1")]);
        install_app(ok.path(), dir.path(), "klyn").unwrap();
        let wrong = zip_with(&[("outro", b"x")]);
        let err = install_app(wrong.path(), dir.path(), "klyn").unwrap_err();
        assert!(matches!(err, DistError::MissingExecutable(_)));
        assert_eq!(fs::read(app_dir(dir.path()).join("klyn")).unwrap(), b"v1");
        assert!(!dir.path().join(".app.staging").exists());
    }
}

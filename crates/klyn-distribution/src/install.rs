//! Instalação de uma versão: extrai em pasta temporária e troca por renomeação, de modo que
//! uma falha no meio nunca deixa uma versão pela metade.

use std::fs;
use std::path::{Path, PathBuf};

use crate::extract::{extract_zip, Limits};
use crate::feed::parse_version;
use crate::paths::version_dir;
use crate::DistError;

/// Instala `archive` como `versions/<version>` dentro de `install`. Devolve a pasta final.
/// Uma instalação existente da mesma versão é substituída só depois de a nova estar completa.
pub fn install_version(
    archive: &Path,
    install: &Path,
    version: &str,
) -> Result<PathBuf, DistError> {
    let version = parse_version(version)?.to_string();
    let final_dir = version_dir(install, &version);
    let staging = install.join("versions").join(format!(".{version}.staging"));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|e| DistError::io(&staging, e))?;
    }
    if let Err(e) = extract_zip(archive, &staging, Limits::default()) {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    if final_dir.exists() {
        fs::remove_dir_all(&final_dir).map_err(|e| DistError::io(&final_dir, e))?;
    }
    fs::rename(&staging, &final_dir).map_err(|e| DistError::io(&final_dir, e))?;
    Ok(final_dir)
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
    fn installs_and_replaces_a_version() {
        let dir = tempfile::tempdir().unwrap();
        let first = zip_with(&[("klyn.exe", b"v1"), ("velho.txt", b"x")]);
        let out = install_version(first.path(), dir.path(), "0.11.0").unwrap();
        assert_eq!(fs::read(out.join("klyn.exe")).unwrap(), b"v1");
        let second = zip_with(&[("klyn.exe", b"v2")]);
        let out = install_version(second.path(), dir.path(), "0.11.0").unwrap();
        assert_eq!(fs::read(out.join("klyn.exe")).unwrap(), b"v2");
        assert!(!out.join("velho.txt").exists());
    }

    #[test]
    fn failed_extraction_keeps_the_previous_version_and_leaves_no_staging() {
        let dir = tempfile::tempdir().unwrap();
        let ok = zip_with(&[("klyn.exe", b"v1")]);
        install_version(ok.path(), dir.path(), "0.11.0").unwrap();
        let bad = zip_with(&[("../fora", b"x")]);
        assert!(install_version(bad.path(), dir.path(), "0.11.0").is_err());
        let kept = version_dir(dir.path(), "0.11.0").join("klyn.exe");
        assert_eq!(fs::read(kept).unwrap(), b"v1");
        assert!(!dir.path().join("versions/.0.11.0.staging").exists());
    }

    #[test]
    fn version_text_cannot_escape_the_install_folder() {
        let dir = tempfile::tempdir().unwrap();
        let z = zip_with(&[("a", b"1")]);
        assert!(install_version(z.path(), dir.path(), "../../x").is_err());
    }
}

//! Lista de hashes dos arquivos instalados e verificação posterior.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::download::hex;
use crate::paths::Layout;
use crate::state::write_atomic;
use crate::DistError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Manifest {
    files: BTreeMap<String, String>,
}

/// Resultado de `verify`. Arquivos a mais em `app\` não contam como problema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityReport {
    pub ok: bool,
    pub checked: usize,
    pub missing: Vec<String>,
    pub modified: Vec<String>,
}

fn hash_file(path: &Path) -> Result<String, DistError> {
    let mut file = File::open(path).map_err(|e| DistError::io(path, e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| DistError::io(path, e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(hasher.finalize().as_slice()))
}

fn collect(dir: &Path, base: &Path, out: &mut BTreeMap<String, String>) -> Result<(), DistError> {
    for entry in fs::read_dir(dir).map_err(|e| DistError::io(dir, e))? {
        let entry = entry.map_err(|e| DistError::io(dir, e))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| DistError::io(&path, e))?;
        if kind.is_dir() {
            collect(&path, base, out)?;
        } else if kind.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|_| DistError::Archive(path.display().to_string()))?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.insert(rel, hash_file(&path)?);
        }
    }
    Ok(())
}

/// Registra o SHA-256 de cada arquivo de `app\`.
pub fn write_manifest(layout: &Layout) -> Result<(), DistError> {
    let mut files = BTreeMap::new();
    collect(&layout.app(), &layout.app(), &mut files)?;
    let text = serde_json::to_string(&Manifest { files })
        .map_err(|e| DistError::Archive(e.to_string()))?;
    write_atomic(&layout.integrity_file(), text.as_bytes())
}

/// Confere `app\` contra a lista gravada na instalação.
pub fn verify(layout: &Layout) -> Result<IntegrityReport, DistError> {
    if !layout.app().is_dir() {
        return Err(DistError::NotInstalled);
    }
    let text = fs::read_to_string(layout.integrity_file())
        .map_err(|e| DistError::io(layout.integrity_file(), e))?;
    let manifest: Manifest =
        serde_json::from_str(&text).map_err(|e| DistError::Archive(e.to_string()))?;
    let mut missing = Vec::new();
    let mut modified = Vec::new();
    for (rel, expected) in &manifest.files {
        let path = rel
            .split('/')
            .fold(layout.app(), |acc, part| acc.join(part));
        if !path.is_file() {
            missing.push(rel.clone());
        } else if hash_file(&path)? != *expected {
            modified.push(rel.clone());
        }
    }
    Ok(IntegrityReport {
        ok: missing.is_empty() && modified.is_empty(),
        checked: manifest.files.len(),
        missing,
        modified,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_missing_and_modified_files() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        fs::create_dir_all(layout.app().join("res")).unwrap();
        fs::write(layout.app().join("Klyn.exe"), b"exe").unwrap();
        fs::write(layout.app().join("res/a.bin"), b"a").unwrap();
        write_manifest(&layout).unwrap();
        let ok = verify(&layout).unwrap();
        assert!(ok.ok && ok.checked == 2);

        fs::write(layout.app().join("Klyn.exe"), b"alterado").unwrap();
        fs::remove_file(layout.app().join("res/a.bin")).unwrap();
        fs::write(layout.app().join("extra.txt"), b"x").unwrap();
        let bad = verify(&layout).unwrap();
        assert!(!bad.ok);
        assert_eq!(bad.modified, ["Klyn.exe"]);
        assert_eq!(bad.missing, ["res/a.bin"]);
    }

    #[test]
    fn needs_an_installation() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            verify(&Layout::new(dir.path())),
            Err(DistError::NotInstalled)
        ));
    }
}

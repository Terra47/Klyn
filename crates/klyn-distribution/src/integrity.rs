//! Conferência da instalação: o executável instalado ainda é o mesmo que foi gravado.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::paths::{app_dir, integrity_path};
use crate::state::State;
use crate::DistError;

/// Resultado da conferência de uma instalação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integrity {
    /// O executável existe e o SHA-256 bate com o registrado na instalação.
    Intact,
    /// O executável existe, mas a instalação é antiga e não guardou o SHA-256.
    PresentNoRecord,
    /// O executável existe e o SHA-256 é diferente do registrado.
    Changed,
    /// O executável não está mais na pasta.
    Missing,
}

/// SHA-256 de um arquivo, em hexadecimal minúsculo.
pub fn hash_file(path: &Path) -> Result<String, DistError> {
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
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Grava `integrity.json`: SHA-256 de cada arquivo de `app/`, por caminho relativo com `/`.
/// A escrita é atômica (arquivo ao lado e renomeia).
pub fn write_manifest(install: &Path) -> Result<(), DistError> {
    let root = app_dir(install);
    let mut map = BTreeMap::new();
    collect(&root, &root, &mut map)?;
    let json = serde_json::to_string_pretty(&map).map_err(|e| DistError::Feed(e.to_string()))?;
    let tmp = install.join("integrity.json.tmp");
    fs::write(&tmp, json).map_err(|e| DistError::io(&tmp, e))?;
    let dest = integrity_path(install);
    fs::rename(&tmp, &dest).map_err(|e| DistError::io(&dest, e))
}

fn collect(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<(), DistError> {
    for entry in fs::read_dir(dir).map_err(|e| DistError::io(dir, e))? {
        let entry = entry.map_err(|e| DistError::io(dir, e))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| DistError::io(&path, e))?;
        if kind.is_dir() {
            collect(root, &path, out)?;
        } else if kind.is_file() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.insert(rel, hash_file(&path)?);
        }
    }
    Ok(())
}

/// Lê `integrity.json`. `None` se não existe ou está ilegível (instalação antiga).
fn read_manifest(install: &Path) -> Option<BTreeMap<String, String>> {
    let text = fs::read_to_string(integrity_path(install)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Confere a instalação contra o registro em `state` e, se existir, contra `integrity.json`
/// (todos os arquivos). Qualquer arquivo alterado ou ausente conta como `Changed`.
pub fn verify_install(install: &Path, state: &State) -> Result<Integrity, DistError> {
    let root = app_dir(install);
    let exe = root.join(&state.executable);
    if !exe.is_file() {
        return Ok(Integrity::Missing);
    }
    if let Some(expected) = &state.exe_sha256 {
        if hash_file(&exe)? != expected.to_ascii_lowercase() {
            return Ok(Integrity::Changed);
        }
    }
    if let Some(manifest) = read_manifest(install) {
        for (rel, hash) in &manifest {
            if rel.split('/').any(|p| p == ".." || p.is_empty()) {
                return Ok(Integrity::Changed);
            }
            let file = root.join(rel);
            if !file.is_file() || hash_file(&file)? != hash.to_ascii_lowercase() {
                return Ok(Integrity::Changed);
            }
        }
        return Ok(Integrity::Intact);
    }
    Ok(if state.exe_sha256.is_some() {
        Integrity::Intact
    } else {
        Integrity::PresentNoRecord
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setup(dir: &Path, content: &[u8]) -> State {
        let app = app_dir(dir);
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("klyn"), content).unwrap();
        State {
            version: "0.11.0".into(),
            target: "linux-x86_64".into(),
            executable: "klyn".into(),
            exe_sha256: Some(hash_file(&app.join("klyn")).unwrap()),
        }
    }

    #[test]
    fn hash_conhecido() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a");
        fs::write(&p, b"abc").unwrap();
        assert_eq!(
            hash_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn instalacao_intacta_alterada_e_ausente() {
        let d = tempfile::tempdir().unwrap();
        let st = setup(d.path(), b"binario");
        assert_eq!(verify_install(d.path(), &st).unwrap(), Integrity::Intact);
        fs::write(app_dir(d.path()).join("klyn"), b"outro").unwrap();
        assert_eq!(verify_install(d.path(), &st).unwrap(), Integrity::Changed);
        fs::remove_file(app_dir(d.path()).join("klyn")).unwrap();
        assert_eq!(verify_install(d.path(), &st).unwrap(), Integrity::Missing);
    }

    #[test]
    fn sem_registro_so_confirma_presenca() {
        let d = tempfile::tempdir().unwrap();
        let mut st = setup(d.path(), b"x");
        st.exe_sha256 = None;
        assert_eq!(
            verify_install(d.path(), &st).unwrap(),
            Integrity::PresentNoRecord
        );
    }

    #[test]
    fn lista_de_integridade_pega_arquivo_secundario() {
        let d = tempfile::tempdir().unwrap();
        let st = setup(d.path(), b"binario");
        let lib = app_dir(d.path()).join("lib");
        fs::create_dir_all(&lib).unwrap();
        fs::write(lib.join("a.dll"), b"a").unwrap();
        write_manifest(d.path()).unwrap();
        assert!(integrity_path(d.path()).is_file());
        assert_eq!(verify_install(d.path(), &st).unwrap(), Integrity::Intact);
        fs::write(lib.join("a.dll"), b"b").unwrap();
        assert_eq!(verify_install(d.path(), &st).unwrap(), Integrity::Changed);
        fs::write(lib.join("a.dll"), b"a").unwrap();
        fs::remove_file(lib.join("a.dll")).unwrap();
        assert_eq!(verify_install(d.path(), &st).unwrap(), Integrity::Changed);
    }
}

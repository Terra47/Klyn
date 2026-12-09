//! Conferência da instalação: o executável instalado ainda é o mesmo que foi gravado.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::paths::app_dir;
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

/// Confere o executável instalado contra o registro em `state`.
pub fn verify_install(install: &Path, state: &State) -> Result<Integrity, DistError> {
    let exe = app_dir(install).join(&state.executable);
    if !exe.is_file() {
        return Ok(Integrity::Missing);
    }
    match &state.exe_sha256 {
        None => Ok(Integrity::PresentNoRecord),
        Some(expected) => Ok(if hash_file(&exe)? == expected.to_ascii_lowercase() {
            Integrity::Intact
        } else {
            Integrity::Changed
        }),
    }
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
}

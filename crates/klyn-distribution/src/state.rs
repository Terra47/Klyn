//! Estado da instalação: qual versão está em `app/` e qual executável abrir.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::feed::parse_version;
use crate::paths::{app_dir, state_path};
use crate::DistError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub version: String,
    /// Plataforma do pacote instalado, por exemplo `windows-x86_64`.
    pub target: String,
    pub executable: String,
    /// SHA-256 do executável logo após a instalação. Instalações antigas não têm o registro.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe_sha256: Option<String>,
}

/// Lê o estado. Devolve `None` se não existe, está corrompido ou aponta para algo que não
/// está mais no disco (nesse caso o launcher oferece instalar de novo).
pub fn read_state(install: &Path) -> Option<State> {
    let text = fs::read_to_string(state_path(install)).ok()?;
    let state: State = serde_json::from_str(&text).ok()?;
    parse_version(&state.version).ok()?;
    app_dir(install)
        .join(&state.executable)
        .is_file()
        .then_some(state)
}

/// Grava o estado de forma atômica: escreve num arquivo ao lado e renomeia.
pub fn write_state(install: &Path, state: &State) -> Result<(), DistError> {
    let path = state_path(install);
    let tmp = install.join("state.json.tmp");
    let json = serde_json::to_string_pretty(state).map_err(|e| DistError::Feed(e.to_string()))?;
    fs::write(&tmp, json).map_err(|e| DistError::io(&tmp, e))?;
    fs::rename(&tmp, &path).map_err(|e| DistError::io(&path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State {
            version: "0.11.0".into(),
            target: "linux-x86_64".into(),
            executable: "klyn".into(),
            exe_sha256: None,
        }
    }

    #[test]
    fn round_trips_only_while_the_executable_exists() {
        let dir = tempfile::tempdir().unwrap();
        write_state(dir.path(), &state()).unwrap();
        assert!(read_state(dir.path()).is_none(), "sem executável no disco");
        fs::create_dir_all(app_dir(dir.path())).unwrap();
        fs::write(app_dir(dir.path()).join("klyn"), b"x").unwrap();
        assert_eq!(read_state(dir.path()), Some(state()));
    }

    #[test]
    fn ignores_corrupted_state() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(state_path(dir.path()), "{ não é json").unwrap();
        assert!(read_state(dir.path()).is_none());
    }
}

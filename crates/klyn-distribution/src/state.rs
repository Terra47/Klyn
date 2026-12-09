//! Registro da versão instalada em `state.json`.

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::paths::Layout;
use crate::DistError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub version: String,
    /// Segundos desde 1970-01-01 UTC.
    pub installed_at: u64,
}

impl State {
    pub fn now(version: &str) -> Self {
        State {
            version: version.to_string(),
            installed_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        }
    }
}

/// Lê o estado. Arquivo ausente ou ilegível conta como "não instalado": uma nova instalação
/// o reescreve.
pub fn load(layout: &Layout) -> Option<State> {
    let text = fs::read_to_string(layout.state_file()).ok()?;
    let state: State = serde_json::from_str(&text).ok()?;
    crate::feed::parse_version(&state.version).ok()?;
    Some(state)
}

/// Grava por arquivo temporário e renomeação, então uma queda de energia não deixa o JSON pela
/// metade.
pub fn save(layout: &Layout, state: &State) -> Result<(), DistError> {
    let text = serde_json::to_string_pretty(state).map_err(|e| DistError::Feed(e.to_string()))?;
    write_atomic(&layout.state_file(), text.as_bytes())
}

pub(crate) fn write_atomic(path: &std::path::Path, data: &[u8]) -> Result<(), DistError> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data).map_err(|e| DistError::io(&tmp, e))?;
    fs::rename(&tmp, path).map_err(|e| DistError::io(path, e))
}

/// Versão instalada: o estado só vale se a pasta `app\` existe.
pub fn installed_version(layout: &Layout) -> Option<String> {
    let state = load(layout)?;
    layout.app().is_dir().then_some(state.version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_tolerates_garbage() {
        let dir = tempfile::tempdir().unwrap();
        let layout = Layout::new(dir.path());
        assert!(load(&layout).is_none());
        save(&layout, &State::now("0.11.0")).unwrap();
        assert_eq!(load(&layout).unwrap().version, "0.11.0");
        assert!(installed_version(&layout).is_none());
        fs::create_dir(layout.app()).unwrap();
        assert_eq!(installed_version(&layout).as_deref(), Some("0.11.0"));
        fs::write(layout.state_file(), "{ quebrado").unwrap();
        assert!(load(&layout).is_none());
        fs::write(
            layout.state_file(),
            r#"{"version":"../x","installed_at":1}"#,
        )
        .unwrap();
        assert!(load(&layout).is_none());
    }
}

//! Preferências do launcher, guardadas em `<install>/launcher-settings.json`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::DistError;

/// O que o launcher faz ao abrir quando o Klyn já está instalado e atualizado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum OpenBehavior {
    /// Fica na tela do launcher (padrão).
    #[default]
    Stay,
    /// Abre o Klyn sozinho, com alguns segundos para cancelar.
    OpenKlyn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub open_behavior: OpenBehavior,
}

/// Caminho do arquivo de preferências.
pub fn settings_path(install: &Path) -> PathBuf {
    install.join("launcher-settings.json")
}

/// Lê as preferências. Arquivo ausente ou corrompido volta ao padrão, sem erro.
pub fn read_settings(install: &Path) -> Settings {
    fs::read_to_string(settings_path(install))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Grava as preferências de forma atômica.
pub fn write_settings(install: &Path, settings: &Settings) -> Result<(), DistError> {
    fs::create_dir_all(install).map_err(|e| DistError::io(install, e))?;
    let path = settings_path(install);
    let tmp = install.join("launcher-settings.json.tmp");
    let json =
        serde_json::to_string_pretty(settings).map_err(|e| DistError::Feed(e.to_string()))?;
    fs::write(&tmp, json).map_err(|e| DistError::io(&tmp, e))?;
    fs::rename(&tmp, &path).map_err(|e| DistError::io(&path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padrao_quando_nao_existe_ou_esta_corrompido() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(read_settings(d.path()).open_behavior, OpenBehavior::Stay);
        fs::write(settings_path(d.path()), "{ não é json").unwrap();
        assert_eq!(read_settings(d.path()).open_behavior, OpenBehavior::Stay);
    }

    #[test]
    fn grava_e_le_de_volta() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings {
            open_behavior: OpenBehavior::OpenKlyn,
        };
        write_settings(d.path(), &s).unwrap();
        assert_eq!(read_settings(d.path()), s);
        let text = fs::read_to_string(settings_path(d.path())).unwrap();
        assert!(text.contains("open-klyn"));
    }
}

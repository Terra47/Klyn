//! Pastas do Klyn no perfil do usuário.

use std::path::{Path, PathBuf};

use crate::DistError;

/// Pasta de instalação por usuário: `%LocalAppData%\Klyn` no Windows, `$XDG_DATA_HOME/klyn`
/// (ou `~/.local/share/klyn`) no Linux. Não exige administrador.
pub fn install_dir() -> Result<PathBuf, DistError> {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(|v| PathBuf::from(v).join("Klyn"))
            .ok_or(DistError::NoDataDir)
    }
    #[cfg(not(windows))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".local/share"))
            })
            .ok_or(DistError::NoDataDir)?;
        Ok(base.join("klyn"))
    }
}

/// Pasta de uma versão instalada dentro de `install`.
pub fn version_dir(install: &Path, version: &str) -> PathBuf {
    install.join("versions").join(version)
}

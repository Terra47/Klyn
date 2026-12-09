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

/// Disposição dos arquivos dentro da pasta de instalação.
#[derive(Debug, Clone)]
pub struct Layout {
    root: PathBuf,
}

impl Layout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Layout { root: root.into() }
    }

    pub fn user() -> Result<Self, DistError> {
        install_dir().map(Layout::new)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Arquivos do aplicativo instalado.
    pub fn app(&self) -> PathBuf {
        self.root.join("app")
    }

    /// Downloads e extrações em andamento. Fica no mesmo volume de `app\`, o que permite trocar
    /// as pastas por renomeação.
    pub fn temp(&self) -> PathBuf {
        self.root.join("temp")
    }

    pub fn state_file(&self) -> PathBuf {
        self.root.join("state.json")
    }

    pub fn integrity_file(&self) -> PathBuf {
        self.root.join("integrity.json")
    }

    pub(crate) fn previous_app(&self) -> PathBuf {
        self.root.join("app.old")
    }
}

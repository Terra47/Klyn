//! Pastas do Klyn no perfil do usuário.

use std::path::{Path, PathBuf};

use crate::DistError;

/// Pasta de dados por usuário: `%LocalAppData%\Klyn` no Windows, `$XDG_DATA_HOME/klyn`
/// (ou `~/.local/share/klyn`) no Linux. Não exige administrador nem sudo.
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
        Ok(xdg_data_home()?.join("klyn"))
    }
}

/// `$XDG_DATA_HOME` ou `~/.local/share`. Só faz sentido fora do Windows.
pub fn xdg_data_home() -> Result<PathBuf, DistError> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|v| !v.is_empty())
                .map(|h| PathBuf::from(h).join(".local/share"))
        })
        .ok_or(DistError::NoDataDir)
}

/// Pasta com os arquivos da versão instalada: `<install>/app`.
pub fn app_dir(install: &Path) -> PathBuf {
    install.join("app")
}

/// Arquivo de estado: `<install>/state.json`.
pub fn state_path(install: &Path) -> PathBuf {
    install.join("state.json")
}

/// Lista de SHA-256 de todos os arquivos instalados: `<install>/integrity.json`.
pub fn integrity_path(install: &Path) -> PathBuf {
    install.join("integrity.json")
}

/// Pasta temporária dos downloads: `<install>/downloads`.
pub fn downloads_dir(install: &Path) -> PathBuf {
    install.join("downloads")
}

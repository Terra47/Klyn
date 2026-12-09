//! Atalhos `.lnk` do usuário. Só existe no Windows; não exige administrador.

use std::path::Path;

use crate::DistError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Desktop,
    StartMenu,
}

impl Place {
    /// Nome da pasta especial para `Environment.GetFolderPath`, que respeita redirecionamentos
    /// como o OneDrive.
    fn special_folder(self) -> &'static str {
        match self {
            Place::Desktop => "Desktop",
            Place::StartMenu => "Programs",
        }
    }
}

const SHORTCUT_NAME: &str = "Klyn.lnk";

const CREATE: &str = "$ErrorActionPreference='Stop'; \
$dir=[Environment]::GetFolderPath($env:KLYN_LNK_FOLDER); \
$s=(New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $dir $env:KLYN_LNK_NAME)); \
$s.TargetPath=$env:KLYN_LNK_TARGET; \
$s.WorkingDirectory=(Split-Path $env:KLYN_LNK_TARGET); \
$s.Description='Klyn'; \
$s.Save()";

const REMOVE: &str = "$dir=[Environment]::GetFolderPath($env:KLYN_LNK_FOLDER); \
Remove-Item -LiteralPath (Join-Path $dir $env:KLYN_LNK_NAME) -Force -ErrorAction SilentlyContinue";

/// Cria `Klyn.lnk` em `place` apontando para `target` (o executável do launcher).
pub fn create(place: Place, target: &Path) -> Result<(), DistError> {
    run(CREATE, place, Some(target))
}

/// Remove `Klyn.lnk` de `place`, se existir.
pub fn remove(place: Place) -> Result<(), DistError> {
    run(REMOVE, place, None)
}

#[cfg(windows)]
fn run(script: &str, place: Place, target: Option<&Path>) -> Result<(), DistError> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("KLYN_LNK_FOLDER", place.special_folder())
        .env("KLYN_LNK_NAME", SHORTCUT_NAME)
        .creation_flags(0x0800_0000);
    if let Some(t) = target {
        cmd.env("KLYN_LNK_TARGET", t);
    }
    let out = cmd.output().map_err(|e| DistError::System(e.to_string()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(DistError::System(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ))
    }
}

#[cfg(not(windows))]
fn run(_script: &str, _place: Place, _target: Option<&Path>) -> Result<(), DistError> {
    let _ = (SHORTCUT_NAME, Place::Desktop.special_folder());
    Err(DistError::System(
        "atalhos .lnk só existem no Windows".into(),
    ))
}

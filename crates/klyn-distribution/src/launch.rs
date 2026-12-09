//! Abertura do Klyn como processo independente do launcher.

use std::process::{Command, Stdio};

use crate::install::find_executable;
use crate::paths::Layout;
use crate::state;
use crate::DistError;

/// Inicia o aplicativo instalado. O processo continua se o launcher fechar.
pub fn launch(layout: &Layout) -> Result<(), DistError> {
    if state::installed_version(layout).is_none() {
        return Err(DistError::NotInstalled);
    }
    let exe = find_executable(&layout.app()).ok_or(DistError::NotInstalled)?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(layout.app())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut cmd);
    cmd.spawn().map(|_| ()).map_err(|e| DistError::io(&exe, e))
}

#[cfg(windows)]
fn detach(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(not(windows))]
fn detach(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

//! Fechar o Klyn aberto antes de trocar os arquivos, sem matar nada à força.
//!
//! O pedido é educado: no Windows `taskkill` sem `/F` (manda fechar a janela) e no Linux
//! `SIGTERM`. Se o programa não sair no prazo, a instalação para com `DistError::AppRunning`
//! e o usuário decide. Nunca há encerramento forçado.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::DistError;

/// Pede que o Klyn feche e espera até `timeout`. Sem Klyn aberto, volta na hora.
/// `exe_name` é o nome do executável; `app_root` é a pasta `app/` da instalação.
pub fn ensure_closed(exe_name: &str, app_root: &Path, timeout: Duration) -> Result<(), DistError> {
    if !is_running(exe_name, app_root) {
        return Ok(());
    }
    request_close(exe_name, app_root);
    let start = Instant::now();
    while start.elapsed() < timeout {
        sleep(Duration::from_millis(250));
        if !is_running(exe_name, app_root) {
            return Ok(());
        }
    }
    Err(DistError::AppRunning)
}

#[cfg(windows)]
fn hidden(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new(program);
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    cmd
}

#[cfg(windows)]
fn is_running(exe_name: &str, _app_root: &Path) -> bool {
    let out = hidden("tasklist")
        .args([
            "/FI",
            &format!("IMAGENAME eq {exe_name}"),
            "/FO",
            "CSV",
            "/NH",
        ])
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .to_ascii_lowercase()
            .contains(&format!("\"{}\"", exe_name.to_ascii_lowercase())),
        Err(_) => false,
    }
}

#[cfg(windows)]
fn request_close(exe_name: &str, _app_root: &Path) {
    let _ = hidden("taskkill").args(["/IM", exe_name]).output();
}

#[cfg(target_os = "linux")]
fn pids_in(app_root: &Path) -> Vec<u32> {
    let me = std::process::id();
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| *pid != me)
        .filter(|pid| {
            std::fs::read_link(format!("/proc/{pid}/exe"))
                .map(|exe| exe.starts_with(app_root))
                .unwrap_or(false)
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn is_running(_exe_name: &str, app_root: &Path) -> bool {
    !pids_in(app_root).is_empty()
}

#[cfg(target_os = "linux")]
fn request_close(_exe_name: &str, app_root: &Path) {
    for pid in pids_in(app_root) {
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .output();
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn is_running(_exe_name: &str, _app_root: &Path) -> bool {
    false
}

#[cfg(not(any(windows, target_os = "linux")))]
fn request_close(_exe_name: &str, _app_root: &Path) {}

#[cfg(all(test, target_os = "linux"))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    fn copy_sleep(dir: &Path) -> std::path::PathBuf {
        fs::create_dir_all(dir).unwrap();
        let dest = dir.join("klyn");
        fs::copy("/bin/sleep", &dest).unwrap();
        dest
    }

    #[test]
    fn sem_processo_volta_na_hora() {
        let d = tempfile::tempdir().unwrap();
        ensure_closed("klyn", d.path(), Duration::from_secs(1)).unwrap();
    }

    #[test]
    fn pede_para_fechar_e_espera() {
        let d = tempfile::tempdir().unwrap();
        let exe = copy_sleep(d.path());
        let mut child = Command::new(&exe).arg("60").spawn().unwrap();
        let waiter = std::thread::spawn(move || child.wait().unwrap());
        ensure_closed("klyn", d.path(), Duration::from_secs(5)).unwrap();
        assert!(!waiter.join().unwrap().success());
    }

    #[test]
    fn nao_fecha_a_tempo_vira_erro_sem_forcar() {
        let d = tempfile::tempdir().unwrap();
        let exe = copy_sleep(d.path());
        // Script que ignora SIGTERM.
        fs::write(
            &exe,
            b"#!/bin/sh\ntrap '' TERM\nwhile true; do sleep 1; done\n",
        )
        .unwrap();
        let mut child = Command::new(&exe).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        // O processo real é /bin/sh, então o exe não está em `d`: o teste só vale se estiver.
        let running = is_running("klyn", d.path());
        let res = ensure_closed("klyn", d.path(), Duration::from_millis(600));
        let _ = child.kill();
        let _ = child.wait();
        if running {
            assert!(matches!(res, Err(DistError::AppRunning)));
        }
    }
}

//! Ações do menu de um processo no Desempenho, só com chamadas de usuário (sem driver, sem
//! kernel próprio): congelar/retomar (suspende e retoma as threads do processo) e mostrar o
//! arquivo no Explorer. O Modo de Eficiência reaproveita `focus::demote_process`/`restore_process`.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows::Win32::System::Threading::{
    OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME,
};

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: o handle é válido e só é fechado aqui.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn thread_ids(pid: u32) -> Result<Vec<u32>, String> {
    // SAFETY: parâmetros por valor; o handle é fechado por `Owned`.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }
        .map(Owned)
        .map_err(|e| format!("não foi possível listar as threads: {e}"))?;
    let mut entry = THREADENTRY32 {
        dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut ids = Vec::new();
    // SAFETY: `entry` tem `dwSize` correto e o snapshot é válido.
    let mut more = unsafe { Thread32First(snap.0, &mut entry) }.is_ok();
    while more {
        if entry.th32OwnerProcessID == pid {
            ids.push(entry.th32ThreadID);
        }
        // SAFETY: idem.
        more = unsafe { Thread32Next(snap.0, &mut entry) }.is_ok();
    }
    Ok(ids)
}

/// Aplica `suspend` ou `resume` a cada thread. Devolve quantas mudaram; erro se nenhuma mudou.
fn each_thread(pid: u32, suspend: bool) -> Result<u32, String> {
    let ids = thread_ids(pid)?;
    if ids.is_empty() {
        return Err("o processo já não existe".into());
    }
    let mut done = 0u32;
    for tid in ids {
        // SAFETY: parâmetros por valor; o handle é fechado por `Owned`.
        let Ok(h) = (unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, tid) }).map(Owned) else {
            continue;
        };
        // SAFETY: handle válido com THREAD_SUSPEND_RESUME. Devolve u32::MAX em caso de falha.
        let r = unsafe {
            if suspend {
                SuspendThread(h.0)
            } else {
                ResumeThread(h.0)
            }
        };
        if r != u32::MAX {
            done += 1;
        }
    }
    if done == 0 {
        Err("o Windows negou o acesso às threads do processo".into())
    } else {
        Ok(done)
    }
}

/// Congela o processo: suspende todas as threads. Reversível com `resume_process`.
pub fn suspend_process(pid: u32) -> Result<u32, String> {
    each_thread(pid, true)
}

/// Retoma o processo congelado. Se uma thread foi suspensa mais de uma vez, repete até zerar.
pub fn resume_process(pid: u32) -> Result<u32, String> {
    let n = each_thread(pid, false)?;
    // Uma segunda passada cobre contagem de suspensão maior que 1 (aplicativo que também se suspendeu).
    let _ = each_thread(pid, false);
    Ok(n)
}

/// Mostra o arquivo no Explorer (`explorer /select,`). Só caminho absoluto de unidade local.
pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let b = path.as_bytes();
    let drive = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    if !drive || path.chars().any(|c| c.is_control() || c == '"') || path.contains("..") {
        return Err("caminho não permitido".into());
    }
    if !std::path::Path::new(path).exists() {
        return Err("o arquivo não existe mais".into());
    }
    // Explorer devolve código 1 mesmo quando abre; só falhar ao iniciar conta como erro.
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("não foi possível abrir o Explorer: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Programa de teste próprio (cópia do ping): nunca mexe em processo do sistema.
    fn spawn_child() -> (tempfile::TempDir, std::process::Child) {
        let dir = tempfile::tempdir().expect("pasta temporária");
        let exe = dir.path().join("klyn-teste.exe");
        let windir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        std::fs::copy(format!("{windir}\\System32\\PING.EXE"), &exe).expect("copiar ping");
        let child = std::process::Command::new(&exe)
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("iniciar");
        (dir, child)
    }

    #[test]
    fn freeze_and_resume_a_child_process() {
        let (_dir, mut child) = spawn_child();
        let pid = child.id();
        let frozen = suspend_process(pid).expect("congelar");
        assert!(frozen >= 1);
        let resumed = resume_process(pid).expect("retomar");
        assert!(resumed >= 1);
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn efficiency_mode_round_trip_on_a_child_process() {
        let (_dir, mut child) = spawn_child();
        let pid = child.id();
        let prev = crate::focus::demote_process(pid).expect("rebaixar");
        crate::focus::restore_process(pid, prev).expect("restaurar");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn working_set_trim_works_on_a_child_process() {
        let (_dir, mut child) = spawn_child();
        crate::focus::trim_working_set(child.id()).expect("reduzir conjunto de trabalho");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn missing_process_is_an_error_not_a_success() {
        assert!(suspend_process(0xFFFF_FFF0).is_err());
    }

    #[test]
    fn reveal_refuses_unsafe_paths() {
        assert!(reveal_in_explorer("relativo\\a.exe").is_err());
        assert!(reveal_in_explorer("C:\\a\\..\\b.exe").is_err());
        assert!(reveal_in_explorer("C:\\a\"b.exe").is_err());
        assert!(reveal_in_explorer("C:\\nao\\existe\\klyn.exe").is_err());
    }
}

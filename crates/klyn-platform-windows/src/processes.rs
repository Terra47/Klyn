//! Lista de processos. O que o sistema nega aparece como `Access::Denied`.

use klyn_platform::model::{Access, ProcessInfo};
use klyn_platform::{PlatformError, ProcessSource};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Debug, Default)]
pub struct WindowsProcesses;

/// Fecha o handle ao sair de escopo.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: o handle é válido e só é fechado aqui.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn classify(e: &windows::core::Error) -> Access<()> {
    if e.code() == ERROR_ACCESS_DENIED.to_hresult() {
        Access::Denied
    } else {
        Access::Unavailable {
            reason: format!("erro do sistema {e}"),
        }
    }
}

fn name_from(entry: &PROCESSENTRY32W) -> String {
    let end = entry
        .szExeFile
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(entry.szExeFile.len());
    String::from_utf16_lossy(&entry.szExeFile[..end])
}

fn details(pid: u32) -> (Access<String>, Access<u64>) {
    // SAFETY: parâmetros por valor; o handle retornado é encapsulado em `Owned`.
    let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(h) => Owned(h),
        Err(e) => {
            let reason = |a: Access<()>| match a {
                Access::Denied => (Access::Denied, Access::Denied),
                _ => (
                    Access::Unavailable {
                        reason: format!("OpenProcess falhou: {e}"),
                    },
                    Access::Unavailable {
                        reason: format!("OpenProcess falhou: {e}"),
                    },
                ),
            };
            return reason(classify(&e));
        }
    };

    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` e `len` válidos; `len` informa a capacidade em caracteres.
    let path = match unsafe {
        QueryFullProcessImageNameW(
            handle.0,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    } {
        Ok(()) => Access::Available(String::from_utf16_lossy(&buf[..len as usize])),
        Err(e) => match classify(&e) {
            Access::Denied => Access::Denied,
            _ => Access::Unavailable {
                reason: format!("QueryFullProcessImageNameW falhou: {e}"),
            },
        },
    };

    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // SAFETY: `counters` válido e `cb` preenchido.
    let memory = match unsafe { GetProcessMemoryInfo(handle.0, &mut counters, counters.cb) } {
        Ok(()) => Access::Available(counters.WorkingSetSize as u64),
        Err(e) => match classify(&e) {
            Access::Denied => Access::Denied,
            _ => Access::Unavailable {
                reason: format!("GetProcessMemoryInfo falhou: {e}"),
            },
        },
    };
    (path, memory)
}

impl ProcessSource for WindowsProcesses {
    fn processes(&self) -> klyn_platform::Result<Vec<ProcessInfo>> {
        // SAFETY: snapshot de processos; o handle é encapsulado em `Owned`.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
            .map(Owned)
            .map_err(|e| PlatformError::Os(format!("CreateToolhelp32Snapshot falhou: {e}")))?;

        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut out = Vec::new();
        // SAFETY: `entry.dwSize` preenchido; o snapshot é válido.
        let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) }.is_ok();
        while more {
            let pid = entry.th32ProcessID;
            let (path, working_set_bytes) = if pid == 0 {
                (
                    Access::Unavailable {
                        reason: "processo ocioso do sistema".into(),
                    },
                    Access::Unavailable {
                        reason: "processo ocioso do sistema".into(),
                    },
                )
            } else {
                details(pid)
            };
            out.push(ProcessInfo {
                pid,
                parent_pid: Access::Available(entry.th32ParentProcessID),
                image_name: name_from(&entry),
                path,
                working_set_bytes,
                threads: Access::Available(entry.cntThreads),
            });
            // SAFETY: mesmo contrato do `Process32FirstW`.
            more = unsafe { Process32NextW(snapshot.0, &mut entry) }.is_ok();
        }
        Ok(out)
    }
}

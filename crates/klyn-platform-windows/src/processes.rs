//! Lista de processos. O que o sistema nega aparece como `Access::Denied`.

use klyn_platform::model::{Access, ProcessInfo};
use klyn_platform::{PlatformError, ProcessSource};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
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

fn filetime_u64(f: FILETIME) -> u64 {
    (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
}

fn details(pid: u32) -> (Access<String>, Access<u64>, Access<u64>, Access<u64>) {
    // SAFETY: parâmetros por valor; o handle retornado é encapsulado em `Owned`.
    let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(h) => Owned(h),
        Err(e) => {
            let reason = |a: Access<()>| match a {
                Access::Denied => (
                    Access::Denied,
                    Access::Denied,
                    Access::Denied,
                    Access::Denied,
                ),
                _ => {
                    let why = || format!("OpenProcess falhou: {e}");
                    (
                        Access::Unavailable { reason: why() },
                        Access::Unavailable { reason: why() },
                        Access::Unavailable { reason: why() },
                        Access::Unavailable { reason: why() },
                    )
                }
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

    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: `PROCESS_MEMORY_COUNTERS_EX` começa com os campos de `PROCESS_MEMORY_COUNTERS`
    // (é o uso documentado da API) e `cb` informa o tamanho real do buffer.
    let queried = unsafe {
        GetProcessMemoryInfo(
            handle.0,
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    };
    let (memory, private) = match queried {
        Ok(()) => (
            Access::Available(counters.WorkingSetSize as u64),
            Access::Available(counters.PrivateUsage as u64),
        ),
        Err(e) => {
            let make = || match classify(&e) {
                Access::Denied => Access::Denied,
                _ => Access::Unavailable {
                    reason: format!("GetProcessMemoryInfo falhou: {e}"),
                },
            };
            (make(), make())
        }
    };

    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: os quatro FILETIME são válidos e o handle tem direito de consulta.
    let cpu = match unsafe {
        GetProcessTimes(handle.0, &mut created, &mut exited, &mut kernel, &mut user)
    } {
        Ok(()) => Access::Available(filetime_u64(kernel).saturating_add(filetime_u64(user))),
        Err(e) => match classify(&e) {
            Access::Denied => Access::Denied,
            _ => Access::Unavailable {
                reason: format!("GetProcessTimes falhou: {e}"),
            },
        },
    };
    (path, memory, private, cpu)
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
            let (path, working_set_bytes, private_bytes, cpu_time_100ns) = if pid == 0 {
                let why = || "processo ocioso do sistema".to_string();
                (
                    Access::Unavailable { reason: why() },
                    Access::Unavailable { reason: why() },
                    Access::Unavailable { reason: why() },
                    Access::Unavailable { reason: why() },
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
                private_bytes,
                threads: Access::Available(entry.cntThreads),
                cpu_time_100ns,
            });
            // SAFETY: mesmo contrato do `Process32FirstW`.
            more = unsafe { Process32NextW(snapshot.0, &mut entry) }.is_ok();
        }
        Ok(out)
    }
}

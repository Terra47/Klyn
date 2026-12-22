//! Modo Foco no Windows, só com chamadas de usuário (sem driver, sem kernel próprio, sem injeção):
//! prioridade baixa + Modo de Eficiência (EcoQoS) em processos de segundo plano, plano de energia,
//! tela cheia e enxugamento do conjunto de trabalho. Tudo o que muda guarda o valor anterior.

use windows::core::GUID;
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::System::Power::{PowerGetActiveScheme, PowerSetActiveScheme};
use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::Threading::{
    GetPriorityClass, OpenProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
    BELOW_NORMAL_PRIORITY_CLASS, PROCESS_ACCESS_RIGHTS, PROCESS_CREATION_FLAGS,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_SET_QUOTA,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: o handle é válido e só é fechado aqui.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn open(pid: u32, rights: u32) -> Result<Owned, String> {
    // SAFETY: parâmetros por valor; o handle devolvido é fechado por `Owned`.
    unsafe { OpenProcess(PROCESS_ACCESS_RIGHTS(rights), false, pid) }
        .map(Owned)
        .map_err(|e| format!("o Windows negou o acesso ao processo: {e}"))
}

fn throttle(h: &Owned, on: bool) -> Result<(), String> {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: if on {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
        StateMask: if on {
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
        } else {
            0
        },
    };
    // SAFETY: `state` é válido durante a chamada e o tamanho informado é o da estrutura.
    unsafe {
        SetProcessInformation(
            h.0,
            ProcessPowerThrottling,
            std::ptr::addr_of!(state).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    }
    .map_err(|e| format!("Modo de Eficiência: {e}"))
}

/// Rebaixa o processo: prioridade abaixo do normal + EcoQoS. Devolve a prioridade que ele tinha.
pub fn demote_process(pid: u32) -> Result<u32, String> {
    let h = open(
        pid,
        PROCESS_SET_INFORMATION.0 | PROCESS_QUERY_LIMITED_INFORMATION.0,
    )?;
    // SAFETY: handle válido com PROCESS_QUERY_LIMITED_INFORMATION.
    let prev = unsafe { GetPriorityClass(h.0) };
    if prev == 0 {
        return Err("não foi possível ler a prioridade atual".into());
    }
    // SAFETY: handle válido com PROCESS_SET_INFORMATION.
    unsafe { SetPriorityClass(h.0, BELOW_NORMAL_PRIORITY_CLASS) }
        .map_err(|e| format!("prioridade: {e}"))?;
    // O Modo de Eficiência é um extra: se falhar, a prioridade já foi aplicada e será revertida.
    let _ = throttle(&h, true);
    Ok(prev)
}

/// Devolve a prioridade anterior e tira o Modo de Eficiência (volta a ser decisão do Windows).
pub fn restore_process(pid: u32, prev_priority: u32) -> Result<(), String> {
    let h = open(pid, PROCESS_SET_INFORMATION.0)?;
    let _ = throttle(&h, false);
    // SAFETY: handle válido com PROCESS_SET_INFORMATION.
    unsafe { SetPriorityClass(h.0, PROCESS_CREATION_FLAGS(prev_priority)) }
        .map_err(|e| format!("prioridade: {e}"))
}

/// Enxuga o conjunto de trabalho de um processo de segundo plano. O Windows devolve as páginas
/// quando o programa precisar; não encerra nada. Devolve `Ok` se o pedido foi aceito.
pub fn trim_working_set(pid: u32) -> Result<(), String> {
    let h = open(
        pid,
        PROCESS_SET_QUOTA.0 | PROCESS_QUERY_LIMITED_INFORMATION.0,
    )?;
    // SAFETY: handle válido com PROCESS_SET_QUOTA.
    unsafe { EmptyWorkingSet(h.0) }.map_err(|e| format!("conjunto de trabalho: {e}"))
}

/// Alto desempenho (GUID público do Windows).
pub const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

fn guid_text(g: &GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7]
    )
}

fn parse_guid(s: &str) -> Option<GUID> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    if h.len() != 32 {
        return None;
    }
    u128::from_str_radix(&h, 16).ok().map(GUID::from_u128)
}

/// GUID do plano de energia ativo.
pub fn active_power_plan() -> Result<String, String> {
    let mut p: *mut GUID = std::ptr::null_mut();
    // SAFETY: `p` recebe um ponteiro alocado pelo Windows, liberado abaixo com LocalFree.
    let r = unsafe { PowerGetActiveScheme(None, &mut p) };
    if r.0 != 0 || p.is_null() {
        return Err(format!("não foi possível ler o plano de energia ({})", r.0));
    }
    // SAFETY: `p` é um GUID válido devolvido pelo Windows.
    let text = guid_text(unsafe { &*p });
    // SAFETY: o bloco veio do Windows e é liberado uma única vez.
    unsafe { LocalFree(Some(HLOCAL(p.cast()))) };
    Ok(text)
}

pub fn set_power_plan(guid: &str) -> Result<(), String> {
    let g = parse_guid(guid).ok_or("plano de energia inválido")?;
    // SAFETY: `g` é um GUID válido durante a chamada.
    let r = unsafe { PowerSetActiveScheme(None, Some(&g)) };
    if r.0 == 0 {
        Ok(())
    } else {
        Err(format!(
            "o Windows recusou trocar o plano de energia ({})",
            r.0
        ))
    }
}

/// Tela cheia exclusiva (jogo), apresentação ou aplicativo em modo ocupado.
pub fn fullscreen_active() -> bool {
    // SAFETY: sem parâmetros de entrada; devolve o estado do usuário.
    matches!(
        unsafe { SHQueryUserNotificationState() },
        Ok(s) if s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE || s == QUNS_BUSY
    )
}

/// PID do processo dono da janela em primeiro plano (só leitura; nada é injetado nem alterado).
pub fn foreground_process_id() -> Option<u32> {
    // SAFETY: sem parâmetros de entrada; devolve o identificador da janela ativa, que pode ser nulo.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: `hwnd` veio do sistema e `pid` é válido durante a chamada.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    (pid != 0).then_some(pid)
}

/// Esvazia a lista de espera (standby) da memória, pelo mesmo pedido que o próprio Windows usa
/// (`NtSetSystemInformation`, chamada de usuário documentada pela comunidade; nenhum driver).
/// Exige o privilégio `SeProfileSingleProcessPrivilege`, que só vem com administrador: sem ele
/// devolve um erro claro e nada é feito.
pub fn purge_standby_list() -> Result<(), String> {
    use windows::core::{s, w};
    use windows::Win32::Foundation::{GetLastError, ERROR_NOT_ALL_ASSIGNED, LUID};
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    let mut token = HANDLE::default();
    // SAFETY: `token` recebe um handle fechado por `Owned` logo abaixo.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES, &mut token) }
        .map_err(|e| format!("token do processo: {e}"))?;
    let token = Owned(token);
    let mut luid = LUID::default();
    // SAFETY: `luid` é válido para escrita.
    unsafe { LookupPrivilegeValueW(None, w!("SeProfileSingleProcessPrivilege"), &mut luid) }
        .map_err(|e| format!("privilégio: {e}"))?;
    let privileges = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };
    // SAFETY: `privileges` é válido durante a chamada.
    unsafe { AdjustTokenPrivileges(token.0, false, Some(&privileges), 0, None, None) }
        .map_err(|e| format!("privilégio: {e}"))?;
    // SAFETY: lê o último erro do próprio thread, logo após a chamada.
    if unsafe { GetLastError() } == ERROR_NOT_ALL_ASSIGNED {
        return Err("exige executar o Klyn como administrador".into());
    }
    // SAFETY: ntdll sempre está carregada; o ponteiro devolvido tem a assinatura de
    // `NtSetSystemInformation(class, buffer, length) -> NTSTATUS`.
    let call = unsafe {
        let module = GetModuleHandleW(w!("ntdll.dll")).map_err(|e| e.to_string())?;
        GetProcAddress(module, s!("NtSetSystemInformation"))
            .ok_or_else(|| "NtSetSystemInformation não encontrada".to_owned())?
    };
    type NtSet = unsafe extern "system" fn(i32, *mut core::ffi::c_void, u32) -> i32;
    // SAFETY: assinatura conferida acima.
    let nt_set: NtSet = unsafe { std::mem::transmute(call) };
    const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;
    let mut command: i32 = 4; // MemoryPurgeStandbyList
                              // SAFETY: `command` é um i32 válido, do tamanho informado.
    let status = unsafe {
        nt_set(
            SYSTEM_MEMORY_LIST_INFORMATION,
            std::ptr::addr_of_mut!(command).cast(),
            std::mem::size_of::<i32>() as u32,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(format!("o Windows recusou (0x{:08X})", status as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_text_round_trips() {
        let g = parse_guid(HIGH_PERFORMANCE).unwrap();
        assert_eq!(guid_text(&g), HIGH_PERFORMANCE);
        assert!(parse_guid("lixo").is_none());
    }
}

//! Quais processos têm uma janela visível agora. Serve para a revisão de "Liberar memória":
//! programa com janela aberta é programa em uso e nunca é sugerido. Janela minimizada conta
//! como aberta (continua visível para o Windows).

use std::collections::HashSet;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
};

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` é o ponteiro para o HashSet criado em `visible_window_pids`, vivo durante
    // a chamada de EnumWindows e usado só por esta thread.
    let set = unsafe { &mut *(lparam.0 as *mut HashSet<u32>) };
    // SAFETY: `hwnd` vem do próprio EnumWindows.
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        let mut pid = 0u32;
        // SAFETY: `pid` é um u32 local válido para escrita.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid != 0 {
            set.insert(pid);
        }
    }
    BOOL(1)
}

/// PIDs que são dono de ao menos uma janela de nível superior visível.
pub fn visible_window_pids() -> Result<HashSet<u32>, String> {
    let mut set: HashSet<u32> = HashSet::new();
    // SAFETY: o callback só lê o HashSet apontado por `lparam`, que vive até o fim da chamada.
    unsafe {
        EnumWindows(
            Some(collect),
            LPARAM(&mut set as *mut HashSet<u32> as isize),
        )
    }
    .map_err(|e| format!("EnumWindows falhou: {e}"))?;
    Ok(set)
}

/// Abre uma página no navegador padrão. Só aceita `https://` e é chamado apenas com endereços
/// fixos do próprio Klyn (nunca com texto vindo da interface ou de fora).
pub fn open_https_page(url: &str) -> Result<(), String> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    if !url.starts_with("https://") || url.chars().any(|c| c.is_control() || c == ' ') {
        return Err("endereço não permitido".into());
    }
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: cadeias terminadas em zero válidas durante a chamada; sem janela pai.
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Valores acima de 32 indicam sucesso.
    if r.0 as usize > 32 {
        Ok(())
    } else {
        Err("o Windows não conseguiu abrir o navegador".into())
    }
}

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

/// Abre no Explorer a pasta onde o item estava (ou a pasta existente mais próxima acima dela).
/// Só aceita caminho absoluto de unidade local; não abre o item em si, só a pasta.
pub fn open_folder_of(path: &str) -> Result<(), String> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let b = path.as_bytes();
    let drive = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    if !drive || path.chars().any(char::is_control) || path.contains("..") {
        return Err("caminho não permitido".into());
    }
    let mut dir = std::path::Path::new(path).parent();
    while let Some(d) = dir {
        if d.is_dir() {
            break;
        }
        dir = d.parent();
    }
    let Some(dir) = dir else {
        return Err("a pasta não existe mais".into());
    };
    let wide: Vec<u16> = dir
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: cadeia terminada em zero válida durante a chamada; sem janela pai.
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
    if r.0 as usize > 32 {
        Ok(())
    } else {
        Err("o Windows não conseguiu abrir a pasta".into())
    }
}

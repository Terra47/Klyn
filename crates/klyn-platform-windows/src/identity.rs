//! Identidade de processos: dono (usuário) e caminho do executável.

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, TokenUser, SID_NAME_USE, TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: o handle é válido e só é fechado aqui.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn token_user_buffer(token: HANDLE) -> Result<Vec<u64>, String> {
    let mut needed = 0u32;
    // SAFETY: primeira chamada só descobre o tamanho.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut needed) };
    if needed == 0 {
        return Err("GetTokenInformation sem tamanho".into());
    }
    // u64 garante o alinhamento de TOKEN_USER.
    let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
    // SAFETY: `buf` tem ao menos `needed` bytes.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr().cast()),
            needed,
            &mut needed,
        )
    }
    .map_err(|e| format!("GetTokenInformation falhou: {e}"))?;
    Ok(buf)
}

fn process_token(pid: Option<u32>) -> Result<Owned, String> {
    let process = match pid {
        None => {
            // SAFETY: pseudo-handle do processo atual; não precisa ser fechado.
            let h = unsafe { GetCurrentProcess() };
            return open_token(h);
        }
        Some(pid) => {
            // SAFETY: parâmetros por valor.
            Owned(
                unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
                    .map_err(|e| format!("OpenProcess falhou: {e}"))?,
            )
        }
    };
    open_token(process.0)
}

fn open_token(process: HANDLE) -> Result<Owned, String> {
    let mut token = HANDLE::default();
    // SAFETY: `token` recebe o handle aberto.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }
        .map_err(|e| format!("OpenProcessToken falhou: {e}"))?;
    Ok(Owned(token))
}

/// SID (texto, ex.: `S-1-5-21-...`) do usuário do processo atual.
pub fn current_user_sid_string() -> Result<String, String> {
    let token = process_token(None)?;
    let buf = token_user_buffer(token.0)?;
    let user = buf.as_ptr().cast::<TOKEN_USER>();
    let mut out = PWSTR::null();
    // SAFETY: `user` aponta para um TOKEN_USER preenchido pela chamada anterior.
    unsafe { ConvertSidToStringSidW((*user).User.Sid, &mut out) }
        .map_err(|e| format!("ConvertSidToStringSidW falhou: {e}"))?;
    // SAFETY: `out` é uma string terminada em zero alocada pelo sistema.
    let text = unsafe { out.to_string() }.map_err(|e| e.to_string());
    // SAFETY: memória alocada pelo sistema para `out`; liberada uma única vez.
    let _ = unsafe { LocalFree(Some(HLOCAL(out.0.cast()))) };
    text
}

/// Nome da conta (sem domínio) dona do processo `pid`.
pub fn process_user_name(pid: u32) -> Result<String, String> {
    let token = process_token(Some(pid))?;
    let buf = token_user_buffer(token.0)?;
    let user = buf.as_ptr().cast::<TOKEN_USER>();
    let (mut name_len, mut domain_len) = (256u32, 256u32);
    let mut name = vec![0u16; name_len as usize];
    let mut domain = vec![0u16; domain_len as usize];
    let mut kind = SID_NAME_USE::default();
    // SAFETY: buffers locais com os tamanhos informados; o SID vem do token.
    unsafe {
        LookupAccountSidW(
            PCWSTR::null(),
            (*user).User.Sid,
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_len,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_len,
            &mut kind,
        )
    }
    .map_err(|e| format!("LookupAccountSidW falhou: {e}"))?;
    Ok(String::from_utf16_lossy(&name[..name_len as usize]))
}

/// Caminho completo do executável do processo `pid`.
pub fn process_image_path(pid: u32) -> Result<String, String> {
    // SAFETY: parâmetros por valor.
    let h = Owned(
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
            .map_err(|e| format!("OpenProcess falhou: {e}"))?,
    );
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` e `len` válidos.
    unsafe {
        QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
    }
    .map_err(|e| format!("QueryFullProcessImageNameW falhou: {e}"))?;
    Ok(String::from_utf16_lossy(&buf[..len as usize]))
}

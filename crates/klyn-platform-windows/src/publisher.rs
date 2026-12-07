//! Empresa declarada nos metadados (recurso de versão) do executável de um item de
//! inicialização. É o que o próprio arquivo diz de si, não uma verificação de assinatura.

use klyn_platform::model::SignatureStatus;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::Security::WinTrust::{
    WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0,
    WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE,
    WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};

/// Troca `%VAR%` pelo valor da variável de ambiente; variável desconhecida deixa o texto como está.
fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push('%');
                rest = after;
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Caminho do executável citado na linha de comando, com variáveis expandidas.
fn exe_of_command(command: &str) -> Option<String> {
    klyn_platform::split_command_line(&expand_env(command)).map(|(exe, _)| exe)
}

/// Empresa do executável citado na linha de comando, se o arquivo existir e informar uma.
pub fn company_of_command(command: &str) -> Option<String> {
    company_of_file(&exe_of_command(command)?)
}

/// Verifica a assinatura digital (Authenticode) do executável com `WinVerifyTrust`, sem
/// acessar a rede para revogação (cache apenas) e sem mostrar nenhuma janela.
pub fn signature_of_command(command: &str) -> SignatureStatus {
    let Some(exe) = exe_of_command(command) else {
        return SignatureStatus::Unknown;
    };
    if !std::path::Path::new(&exe).is_file() {
        return SignatureStatus::Unknown;
    }
    verify_file(&exe)
}

fn verify_file(path: &str) -> SignatureStatus {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(wide.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: `data` e `file` vivem durante as duas chamadas; `wide` é terminado em nulo.
    // HWND de valor INVALID_HANDLE_VALUE desliga qualquer interface.
    let status = unsafe {
        WinVerifyTrust(
            HWND(-1isize as *mut core::ffi::c_void),
            &mut action,
            std::ptr::addr_of_mut!(data).cast(),
        )
    };
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: libera o estado aberto pela chamada de verificação acima.
    let _ = unsafe {
        WinVerifyTrust(
            HWND(-1isize as *mut core::ffi::c_void),
            &mut action,
            std::ptr::addr_of_mut!(data).cast(),
        )
    };
    classify(status)
}

const TRUST_E_NOSIGNATURE: i32 = 0x800B_0100_u32 as i32;
const TRUST_E_SUBJECT_FORM_UNKNOWN: i32 = 0x800B_0003_u32 as i32;
const TRUST_E_PROVIDER_UNKNOWN: i32 = 0x800B_0001_u32 as i32;

fn classify(status: i32) -> SignatureStatus {
    match status {
        0 => SignatureStatus::Valid,
        TRUST_E_NOSIGNATURE | TRUST_E_SUBJECT_FORM_UNKNOWN | TRUST_E_PROVIDER_UNKNOWN => {
            SignatureStatus::Unsigned
        }
        _ => SignatureStatus::Invalid,
    }
}

fn company_of_file(path: &str) -> Option<String> {
    if !std::path::Path::new(path).is_file() {
        return None;
    }
    let wide = HSTRING::from(path);
    let mut handle = 0u32;
    // SAFETY: `wide` é um caminho terminado em nulo que vive durante a chamada.
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(wide.as_ptr()), Some(&mut handle)) };
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    // u64 garante alinhamento; o buffer tem ao menos `size` bytes.
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    let ptr = buf.as_mut_ptr().cast::<core::ffi::c_void>();
    // SAFETY: `ptr` aponta para `size` bytes graváveis.
    unsafe { GetFileVersionInfoW(PCWSTR(wide.as_ptr()), None, size, ptr) }.ok()?;

    // Pares idioma/código de página; tenta o primeiro, depois os mais comuns.
    let mut langs: Vec<String> = Vec::new();
    let mut lang_ptr: *mut core::ffi::c_void = core::ptr::null_mut();
    let mut lang_len = 0u32;
    let key = HSTRING::from(r"\VarFileInfo\Translation");
    // SAFETY: `ptr` é um bloco de versão válido; a saída aponta para dentro dele.
    let ok = unsafe { VerQueryValueW(ptr, PCWSTR(key.as_ptr()), &mut lang_ptr, &mut lang_len) };
    if ok.as_bool() && !lang_ptr.is_null() && lang_len >= 4 {
        // SAFETY: a documentação garante `lang_len` bytes válidos em `lang_ptr`.
        let raw =
            unsafe { std::slice::from_raw_parts(lang_ptr.cast::<u16>(), (lang_len / 2) as usize) };
        for pair in raw.chunks_exact(2) {
            langs.push(format!("{:04x}{:04x}", pair[0], pair[1]));
        }
    }
    langs.extend([
        "040904b0".to_owned(),
        "040904e4".to_owned(),
        "041604b0".to_owned(),
    ]);

    for lang in langs {
        let sub = HSTRING::from(format!(r"\StringFileInfo\{lang}\CompanyName"));
        let mut val: *mut core::ffi::c_void = core::ptr::null_mut();
        let mut len = 0u32;
        // SAFETY: igual à chamada anterior.
        let ok = unsafe { VerQueryValueW(ptr, PCWSTR(sub.as_ptr()), &mut val, &mut len) };
        if ok.as_bool() && !val.is_null() && len > 0 {
            // SAFETY: `len` caracteres UTF-16 válidos em `val`.
            let chars = unsafe { std::slice::from_raw_parts(val.cast::<u16>(), len as usize) };
            let text = String::from_utf16_lossy(chars);
            let text = text.trim_end_matches('\0').trim();
            if !text.is_empty() {
                return Some(text.to_owned());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{classify, expand_env};
    use klyn_platform::model::SignatureStatus;

    #[test]
    fn classifies_trust_results() {
        assert_eq!(classify(0), SignatureStatus::Valid);
        assert_eq!(classify(0x800B_0100_u32 as i32), SignatureStatus::Unsigned);
        assert_eq!(classify(0x800B_0109_u32 as i32), SignatureStatus::Invalid);
        assert_eq!(classify(0x8009_6010_u32 as i32), SignatureStatus::Invalid);
    }

    #[test]
    fn expands_known_and_keeps_unknown() {
        std::env::set_var("KLYN_TEST_VAR", "C:\\X");
        assert_eq!(expand_env("%KLYN_TEST_VAR%\\a.exe"), "C:\\X\\a.exe");
        assert_eq!(
            expand_env("%KLYN_NAO_EXISTE%\\a.exe"),
            "%KLYN_NAO_EXISTE%\\a.exe"
        );
        assert_eq!(expand_env("50% de desconto"), "50% de desconto");
        assert_eq!(expand_env("sem variaveis"), "sem variaveis");
    }
}

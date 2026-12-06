//! Empresa declarada nos metadados (recurso de versão) do executável de um item de
//! inicialização. É o que o próprio arquivo diz de si, não uma verificação de assinatura.

use windows::core::{HSTRING, PCWSTR};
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

/// Empresa do executável citado na linha de comando, se o arquivo existir e informar uma.
pub fn company_of_command(command: &str) -> Option<String> {
    let (exe, _) = klyn_platform::split_command_line(&expand_env(command))?;
    company_of_file(&exe)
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
    use super::expand_env;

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

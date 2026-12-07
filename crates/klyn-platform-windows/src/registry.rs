//! Acesso mínimo ao registro: leitura em geral; escrita só em HKCU: valor binário
//! (`set_binary_hkcu`, itens de inicialização) e valor de texto (`set_string_hkcu`/`delete_value_hkcu`,
//! sinalizador "executar como administrador" do próprio Klyn).

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_SET_VALUE, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_BINARY, REG_DWORD, REG_EXPAND_SZ,
    REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Root {
    CurrentUser,
    LocalMachine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Default,
    Wow64Bit32,
    Wow64Bit64,
}

pub struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: a chave foi aberta por `Key::open` e só é fechada aqui.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

impl Key {
    pub fn open(root: Root, path: &str, view: View) -> Option<Key> {
        let hroot = match root {
            Root::CurrentUser => HKEY_CURRENT_USER,
            Root::LocalMachine => HKEY_LOCAL_MACHINE,
        };
        let flags = KEY_READ
            | match view {
                View::Default => Default::default(),
                View::Wow64Bit32 => KEY_WOW64_32KEY,
                View::Wow64Bit64 => KEY_WOW64_64KEY,
            };
        let path_w = wide(path);
        let mut out = HKEY::default();
        // SAFETY: `path_w` terminada em zero; `out` recebe a chave aberta.
        let status =
            unsafe { RegOpenKeyExW(hroot, PCWSTR(path_w.as_ptr()), None, flags, &mut out) };
        (status == ERROR_SUCCESS).then_some(Key(out))
    }

    pub fn subkeys(&self) -> Vec<String> {
        let mut names = Vec::new();
        for index in 0.. {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            // SAFETY: `buf` e `len` válidos; demais ponteiros opcionais ficam nulos.
            let status = unsafe {
                RegEnumKeyExW(
                    self.0,
                    index,
                    Some(windows::core::PWSTR(buf.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status != ERROR_SUCCESS {
                break;
            }
            names.push(from_wide(&buf[..len as usize]));
        }
        names
    }

    pub fn value_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for index in 0.. {
            let mut buf = vec![0u16; 16384];
            let mut len = buf.len() as u32;
            // SAFETY: `buf` e `len` válidos; demais ponteiros opcionais ficam nulos.
            let status = unsafe {
                RegEnumValueW(
                    self.0,
                    index,
                    Some(windows::core::PWSTR(buf.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status == ERROR_SUCCESS {
                names.push(from_wide(&buf[..len as usize]));
            } else if status == ERROR_MORE_DATA {
                continue;
            } else {
                break;
            }
        }
        names
    }

    fn raw(&self, name: &str) -> Option<(REG_VALUE_TYPE, Vec<u8>)> {
        let name_w = wide(name);
        let mut kind = REG_VALUE_TYPE::default();
        let mut size = 0u32;
        // SAFETY: primeira chamada só descobre o tamanho.
        let status = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(name_w.as_ptr()),
                None,
                Some(&mut kind),
                None,
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        // SAFETY: `data` tem `size` bytes.
        let status = unsafe {
            RegQueryValueExW(
                self.0,
                PCWSTR(name_w.as_ptr()),
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        data.truncate(size as usize);
        Some((kind, data))
    }

    pub fn string(&self, name: &str) -> Option<String> {
        let (kind, data) = self.raw(name)?;
        if kind != REG_SZ && kind != REG_EXPAND_SZ {
            return None;
        }
        let wide: Vec<u16> = data
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let s = from_wide(&wide);
        (!s.is_empty()).then_some(s)
    }

    pub fn dword(&self, name: &str) -> Option<u32> {
        let (kind, data) = self.raw(name)?;
        if kind != REG_DWORD || data.len() < 4 {
            return None;
        }
        Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
    }

    pub fn binary(&self, name: &str) -> Option<Vec<u8>> {
        self.raw(name).map(|(_, d)| d)
    }
}

/// Grava um valor binário em HKEY_CURRENT_USER (cria a chave se faltar). Nunca exige
/// administrador e nunca toca na máquina.
pub fn set_binary_hkcu(path: &str, name: &str, data: &[u8]) -> Result<(), String> {
    set_binary(HKEY_CURRENT_USER, path, name, data)
}

/// Igual, mas em HKEY_LOCAL_MACHINE: só funciona com administrador (auxiliar elevado).
pub fn set_binary_hklm(path: &str, name: &str, data: &[u8]) -> Result<(), String> {
    set_binary(HKEY_LOCAL_MACHINE, path, name, data)
}

fn set_binary(root: HKEY, path: &str, name: &str, data: &[u8]) -> Result<(), String> {
    let path_w = wide(path);
    let mut key = HKEY::default();
    // SAFETY: `path_w` terminada em zero; `key` recebe a chave aberta/criada.
    let status = unsafe {
        RegCreateKeyExW(
            root,
            PCWSTR(path_w.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("não foi possível abrir a chave ({})", status.0));
    }
    let name_w = wide(name);
    // SAFETY: `key` válido; `name_w` terminada em zero; `data` vive durante a chamada.
    let set = unsafe { RegSetValueExW(key, PCWSTR(name_w.as_ptr()), None, REG_BINARY, Some(data)) };
    // SAFETY: `key` foi aberta acima e só é fechada aqui.
    let _ = unsafe { RegCloseKey(key) };
    if set == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("não foi possível gravar o valor ({})", set.0))
    }
}

/// Grava um valor de texto (REG_SZ) em HKEY_CURRENT_USER, criando a chave se faltar.
pub fn set_string_hkcu(path: &str, name: &str, value: &str) -> Result<(), String> {
    let path_w = wide(path);
    let mut key = HKEY::default();
    // SAFETY: `path_w` terminada em zero; `key` recebe a chave aberta/criada.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path_w.as_ptr()),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("não foi possível abrir a chave ({})", status.0));
    }
    let name_w = wide(name);
    let value_w = wide(value);
    let bytes: Vec<u8> = value_w.iter().flat_map(|c| c.to_le_bytes()).collect();
    // SAFETY: `key` válido; `name_w` terminada em zero; `bytes` vive durante a chamada.
    let set = unsafe { RegSetValueExW(key, PCWSTR(name_w.as_ptr()), None, REG_SZ, Some(&bytes)) };
    // SAFETY: `key` foi aberta acima e só é fechada aqui.
    let _ = unsafe { RegCloseKey(key) };
    if set == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("não foi possível gravar o valor ({})", set.0))
    }
}

/// Apaga um valor de HKEY_CURRENT_USER. Valor que não existe conta como sucesso.
pub fn delete_value_hkcu(path: &str, name: &str) -> Result<(), String> {
    let Some(key) = Key::open_for_write(path) else {
        return Ok(());
    };
    let name_w = wide(name);
    // SAFETY: `key.0` é uma chave aberta com KEY_SET_VALUE; `name_w` terminada em zero.
    let status = unsafe { RegDeleteValueW(key.0, PCWSTR(name_w.as_ptr())) };
    if status == ERROR_SUCCESS || status == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(format!("não foi possível apagar o valor ({})", status.0))
    }
}

impl Key {
    /// Abre uma chave de HKEY_CURRENT_USER para gravar/apagar valores (None se ela não existe).
    fn open_for_write(path: &str) -> Option<Key> {
        let path_w = wide(path);
        let mut out = HKEY::default();
        // SAFETY: `path_w` terminada em zero; `out` recebe a chave aberta.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path_w.as_ptr()),
                None,
                KEY_SET_VALUE,
                &mut out,
            )
        };
        (status == ERROR_SUCCESS).then_some(Key(out))
    }
}

//! Exclusão resistente a TOCTOU (troca do alvo entre a aprovação e a exclusão).
//!
//! 1. abre o alvo SEM seguir pontos de reanálise (`FILE_FLAG_OPEN_REPARSE_POINT`);
//! 2. pergunta ao sistema o caminho REAL pelo handle (`GetFinalPathNameByHandleW`) e exige que
//!    seja o caminho que o plano aprovou. Se um componente virou junction/symlink, o caminho
//!    real é outro e nada é apagado (`TargetChanged`);
//! 3. revalida o caminho real com a política;
//! 4. apaga pelo handle (`FileDispositionInfoEx`), nunca pelo nome.
//!
//! Um ponto de reanálise no próprio alvo é removido como link: o destino dele não é tocado.

use klyn_core::path::NormalizedPath;
use klyn_core::plan::{FailureKind, ItemStatus};
use klyn_core::policy::{Policy, Verdict};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND,
    ERROR_SHARING_VIOLATION, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FileDispositionInfoEx, GetFileInformationByHandle, GetFinalPathNameByHandleW,
    SetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_FLAG_DELETE,
    FILE_DISPOSITION_FLAG_POSIX_SEMANTICS, FILE_DISPOSITION_INFO_EX,
    FILE_DISPOSITION_INFO_EX_FLAGS, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_NAME_NORMALIZED, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    GETFINALPATHNAMEBYHANDLE_FLAGS, OPEN_EXISTING, VOLUME_NAME_DOS,
};

/// Profundidade máxima de recursão: protege contra estruturas patológicas.
const MAX_DEPTH: u32 = 64;
// DELETE (0x00010000) | FILE_READ_ATTRIBUTES (0x0080)
const ACCESS_DELETE_AND_ATTRS: u32 = 0x0001_0000 | 0x0000_0080;

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: o handle é válido e só é fechado aqui.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn failed(kind: FailureKind, detail: impl Into<String>) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.into()),
    }
}

fn classify(e: &windows::core::Error) -> FailureKind {
    let code = e.code();
    if code == ERROR_ACCESS_DENIED.to_hresult() {
        FailureKind::AccessDenied
    } else if code == ERROR_FILE_NOT_FOUND.to_hresult() || code == ERROR_PATH_NOT_FOUND.to_hresult()
    {
        FailureKind::NotFound
    } else if code == ERROR_SHARING_VIOLATION.to_hresult() {
        FailureKind::InUse
    } else {
        FailureKind::Other
    }
}

fn open_no_follow(path: &str) -> Result<Handle, windows::core::Error> {
    let w = wide(path);
    // SAFETY: `w` é terminada em zero e vive durante a chamada.
    let h = unsafe {
        CreateFileW(
            PCWSTR(w.as_ptr()),
            ACCESS_DELETE_AND_ATTRS,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }?;
    Ok(Handle(h))
}

fn final_path(handle: &Handle) -> Result<String, windows::core::Error> {
    let mut buf = vec![0u16; 1024];
    loop {
        // SAFETY: `buf` válido; o retorno informa o tamanho necessário quando insuficiente.
        let n = unsafe {
            GetFinalPathNameByHandleW(
                handle.0,
                &mut buf,
                GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
            )
        } as usize;
        if n == 0 {
            return Err(windows::core::Error::from_thread());
        }
        if n < buf.len() {
            return Ok(String::from_utf16_lossy(&buf[..n]));
        }
        buf = vec![0u16; n + 1];
    }
}

fn delete_by_handle(handle: &Handle) -> Result<(), windows::core::Error> {
    let info = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_INFO_EX_FLAGS(
            FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0,
        ),
    };
    // SAFETY: `info` é do tipo exigido por `FileDispositionInfoEx` e tem o tamanho informado.
    unsafe {
        SetFileInformationByHandle(
            handle.0,
            FileDispositionInfoEx,
            (&raw const info).cast(),
            std::mem::size_of::<FILE_DISPOSITION_INFO_EX>() as u32,
        )
    }
}

/// Apaga `requested` (arquivo, pasta ou ponto de reanálise) de forma segura.
pub fn delete_path_safely(requested: &str, policy: &Policy) -> ItemStatus {
    delete_inner(requested, policy, 0)
}

fn delete_inner(requested: &str, policy: &Policy, depth: u32) -> ItemStatus {
    if depth > MAX_DEPTH {
        return failed(FailureKind::Other, "estrutura de pastas profunda demais");
    }
    let wanted = match NormalizedPath::parse(requested) {
        Ok(p) => p,
        Err(e) => return failed(FailureKind::PolicyDenied, format!("caminho inválido: {e}")),
    };

    // Primeiro a política sobre o caminho pedido: o que é protegido nem chega a ser aberto.
    if let Verdict::Deny(reason) = policy.check_path(requested) {
        return failed(FailureKind::PolicyDenied, format!("{reason:?}"));
    }

    let handle = match open_no_follow(requested) {
        Ok(h) => h,
        Err(e) => return failed(classify(&e), format!("abrir: {e}")),
    };

    // O caminho real, pelo handle, precisa ser o aprovado.
    let real = match final_path(&handle) {
        Ok(p) => p,
        Err(e) => return failed(FailureKind::Other, format!("caminho real: {e}")),
    };
    match NormalizedPath::parse(&real) {
        Ok(real_norm) if real_norm == wanted => {}
        _ => {
            return failed(
                FailureKind::TargetChanged,
                "o caminho real difere do aprovado (link ou junction no caminho)",
            )
        }
    }
    // E o caminho real passa pela política de novo.
    if let Verdict::Deny(reason) = policy.check_path(&real) {
        return failed(FailureKind::PolicyDenied, format!("{reason:?}"));
    }

    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: `info` é uma estrutura local válida.
    if let Err(e) = unsafe { GetFileInformationByHandle(handle.0, &mut info) } {
        return failed(FailureKind::Other, format!("atributos: {e}"));
    }
    let is_link = info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
    let is_dir = info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;

    // Pasta real (não link): esvazia antes, cada filho passando pelas mesmas checagens.
    if is_dir && !is_link {
        let children = match std::fs::read_dir(&real) {
            Ok(rd) => rd,
            Err(e) => return failed(FailureKind::Other, format!("listar: {e}")),
        };
        for child in children.flatten() {
            let child_path = child.path().to_string_lossy().into_owned();
            match delete_inner(&child_path, policy, depth + 1) {
                ItemStatus::Succeeded | ItemStatus::Skipped => {}
                failure => return failure,
            }
        }
    }

    match delete_by_handle(&handle) {
        Ok(()) => ItemStatus::Succeeded,
        Err(e) => failed(classify(&e), format!("apagar: {e}")),
    }
}

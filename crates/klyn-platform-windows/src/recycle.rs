//! Envia um arquivo ou pasta para a Lixeira do Windows (restaura pelo Explorer, não pelo Klyn).
//!
//! Recusa pontos de reanálise no próprio alvo (nunca recicla um link nem o que ele aponta) e
//! revalida o caminho pela política logo antes. Sem diálogos: `FOF_SILENT | FOF_NOCONFIRMATION |
//! FOF_NOERRORUI`. `FOF_ALLOWUNDO` manda para a Lixeira; `FOF_WANTNUKEWARNING` faz o Windows
//! pedir confirmação (aqui, sem diálogo, vira recusa) se o item fosse apagado de vez por não
//! caber na Lixeira ou ela estar desativada no volume. Nesse caso o item é reportado como
//! interrompido, nunca apagado em silêncio.

use klyn_core::path::NormalizedPath;
use klyn_core::plan::{FailureKind, ItemStatus};
use klyn_core::policy::{Policy, Verdict};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{
    SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
    FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW,
};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

fn failed(kind: FailureKind, detail: &str) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.to_owned()),
    }
}

pub fn recycle_path_safely(requested: &str, policy: &Policy) -> ItemStatus {
    if NormalizedPath::parse(requested).is_err() || policy.check_path(requested) != Verdict::Allow {
        return failed(FailureKind::PolicyDenied, "recusado pela política");
    }
    let meta = match std::fs::symlink_metadata(requested) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ItemStatus::Skipped,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return failed(FailureKind::AccessDenied, "acesso negado")
        }
        Err(e) => {
            return failed(
                FailureKind::Other,
                &format!("não foi possível ler o alvo: {e}"),
            )
        }
    };
    // Só symlink e junction contam como link; arquivos do OneDrive e do WOF vão para a Lixeira.
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 && meta.file_type().is_symlink() {
        return failed(
            FailureKind::TargetChanged,
            "o alvo é um link; nada foi enviado para a Lixeira",
        );
    }

    // `pFrom` é uma lista terminada por dois zeros.
    let mut from: Vec<u16> = std::ffi::OsStr::new(requested).encode_wide().collect();
    if from.contains(&0) {
        return failed(FailureKind::Other, "caminho inválido");
    }
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO
            | FOF_NOCONFIRMATION
            | FOF_NOERRORUI
            | FOF_SILENT
            | FOF_WANTNUKEWARNING)
            .0 as u16,
        ..Default::default()
    };
    // SAFETY: `from` vive até o fim da chamada e termina em dois zeros; `op` é local.
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 {
        return failed(
            FailureKind::Other,
            &format!("a Lixeira não aceitou o item (código {code:#x})"),
        );
    }
    if op.fAnyOperationsAborted.as_bool() {
        return failed(FailureKind::Other, "a operação foi interrompida");
    }
    ItemStatus::Succeeded
}

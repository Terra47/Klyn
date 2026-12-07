//! Ponto de restauração do Windows (`SRSetRestorePointW`). Só roda dentro do auxiliar
//! elevado. O Windows, por padrão, cria no máximo um ponto a cada 24 horas e ignora pedidos
//! extras sem erro; por isso o sucesso aqui significa "o Windows aceitou o pedido", e a
//! interface avisa isso. Se a Proteção do Sistema estiver desligada, o erro é devolvido.

use klyn_core::plan::{FailureKind, ItemStatus, Operation};
use klyn_core::policy::{Policy, Verdict};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SERVICE_DISABLED};
use windows::Win32::System::Restore::{
    SRSetRestorePointW, BEGIN_SYSTEM_CHANGE, END_SYSTEM_CHANGE, MODIFY_SETTINGS, RESTOREPOINTINFOW,
    STATEMGRSTATUS,
};

fn failed(kind: FailureKind, detail: impl Into<String>) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.into()),
    }
}

pub fn create_restore_point_safely(description: &str, policy: &Policy) -> ItemStatus {
    let op = Operation::CreateRestorePoint {
        description: description.to_owned(),
    };
    if let Verdict::Deny(reason) = policy.check(&op) {
        return failed(
            FailureKind::PolicyDenied,
            format!("recusado pela política: {reason:?}"),
        );
    }
    // O campo tem 256 unidades UTF-16 (com o nulo); a política já limita a 200 caracteres.
    // A estrutura é `packed`: monta o texto num array local e o copia inteiro.
    let units: Vec<u16> = description.trim().encode_utf16().collect();
    let mut text = [0u16; 256];
    if units.len() >= text.len() {
        return failed(FailureKind::PolicyDenied, "descrição longa demais");
    }
    text[..units.len()].copy_from_slice(&units);
    let info = RESTOREPOINTINFOW {
        dwEventType: BEGIN_SYSTEM_CHANGE,
        dwRestorePtType: MODIFY_SETTINGS,
        llSequenceNumber: 0,
        szDescription: text,
    };

    let mut status = STATEMGRSTATUS::default();
    // SAFETY: `info` e `status` são estruturas válidas que vivem durante a chamada.
    let ok = unsafe { SRSetRestorePointW(std::ptr::addr_of!(info), &mut status) };
    if !ok.as_bool() {
        // Campos de estrutura `packed`: copia por valor.
        let code = { status.nStatus };
        return if code == ERROR_SERVICE_DISABLED {
            failed(
                FailureKind::Other,
                "a Proteção do Sistema está desligada neste computador",
            )
        } else if code == ERROR_ACCESS_DENIED {
            failed(FailureKind::AccessDenied, "o Windows negou o acesso")
        } else {
            failed(
                FailureKind::Other,
                format!("o Windows não criou o ponto (código {})", code.0),
            )
        };
    }

    // Fecha a operação de sistema aberta acima, com o número de sequência devolvido.
    let end = RESTOREPOINTINFOW {
        dwEventType: END_SYSTEM_CHANGE,
        dwRestorePtType: MODIFY_SETTINGS,
        llSequenceNumber: { status.llSequenceNumber },
        szDescription: [0; 256],
    };
    let mut end_status = STATEMGRSTATUS::default();
    // SAFETY: igual à chamada anterior.
    let _ = unsafe { SRSetRestorePointW(std::ptr::addr_of!(end), &mut end_status) };
    ItemStatus::Succeeded
}

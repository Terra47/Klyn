//! Altera o tipo de início de um serviço do Windows (automático, manual, desativado).
//! Só roda dentro do auxiliar elevado: a política é revalidada aqui, o nome é checado e só
//! serviços Win32 (nunca drivers) são alterados. Nada além do tipo de início é tocado
//! (`SERVICE_NO_CHANGE` em todo o resto).

use klyn_core::plan::{FailureKind, ItemStatus, Operation, ServiceStartMode};
use klyn_core::policy::{Policy, Verdict};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SERVICE_DOES_NOT_EXIST};
use windows::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceConfigW,
    ENUM_SERVICE_TYPE, QUERY_SERVICE_CONFIGW, SC_HANDLE, SC_MANAGER_CONNECT, SERVICE_AUTO_START,
    SERVICE_CHANGE_CONFIG, SERVICE_DEMAND_START, SERVICE_DISABLED, SERVICE_ERROR,
    SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG, SERVICE_START_TYPE, SERVICE_WIN32,
};

struct Handle(SC_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: handle válido, fechado uma única vez.
        let _ = unsafe { CloseServiceHandle(self.0) };
    }
}

fn failed(kind: FailureKind, detail: impl Into<String>) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.into()),
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && !name
            .chars()
            .any(|c| c.is_control() || c == '\\' || c == '/')
}

/// O serviço é Win32 (e não driver do núcleo)?
fn is_win32_service(svc: &Handle) -> Result<bool, String> {
    let mut needed = 0u32;
    // SAFETY: primeira chamada só descobre o tamanho.
    let _ = unsafe { QueryServiceConfigW(svc.0, None, 0, &mut needed) };
    if needed == 0 {
        return Err("QueryServiceConfigW sem tamanho".into());
    }
    // u64 garante o alinhamento exigido por QUERY_SERVICE_CONFIGW.
    let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
    let cfg = buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    // SAFETY: `buf` tem ao menos `needed` bytes e alinhamento de 8.
    unsafe { QueryServiceConfigW(svc.0, Some(cfg), needed, &mut needed) }
        .map_err(|e| format!("QueryServiceConfigW falhou: {e}"))?;
    // SAFETY: preenchida pela chamada acima.
    let kind = unsafe { (*cfg).dwServiceType };
    Ok(kind.0 & SERVICE_WIN32.0 != 0)
}

pub fn set_service_start_mode_safely(
    name: &str,
    mode: ServiceStartMode,
    policy: &Policy,
) -> ItemStatus {
    if !valid_name(name) {
        return failed(FailureKind::PolicyDenied, "nome de serviço inválido");
    }
    let operation = Operation::SetServiceStartMode {
        name: name.to_owned(),
        mode,
    };
    // Confirmação reforçada já foi exigida na aprovação do plano; aqui só se recusa o negado.
    if let Verdict::Deny(reason) = policy.check(&operation) {
        return failed(
            FailureKind::PolicyDenied,
            format!("recusado pela política: {reason:?}"),
        );
    }

    // SAFETY: parâmetros válidos; o handle é fechado por `Handle`.
    let scm = match unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT) } {
        Ok(h) => Handle(h),
        Err(e) => return failed(FailureKind::Other, format!("OpenSCManagerW falhou: {e}")),
    };
    let name_w = HSTRING::from(name);
    // SAFETY: `name_w` vive durante a chamada.
    let svc = match unsafe {
        OpenServiceW(
            scm.0,
            PCWSTR(name_w.as_ptr()),
            SERVICE_QUERY_CONFIG | SERVICE_CHANGE_CONFIG,
        )
    } {
        Ok(h) => Handle(h),
        Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => {
            return ItemStatus::Skipped
        }
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => {
            return failed(
                FailureKind::AccessDenied,
                "o Windows negou o acesso ao serviço",
            )
        }
        Err(e) => return failed(FailureKind::Other, format!("OpenServiceW falhou: {e}")),
    };

    match is_win32_service(&svc) {
        Ok(true) => {}
        Ok(false) => {
            return failed(
                FailureKind::PolicyDenied,
                "só serviços do Windows (não drivers) podem ser alterados",
            )
        }
        Err(e) => return failed(FailureKind::Other, e),
    }

    let start = match mode {
        ServiceStartMode::Automatic => SERVICE_AUTO_START,
        ServiceStartMode::Manual => SERVICE_DEMAND_START,
        ServiceStartMode::Disabled => SERVICE_DISABLED,
    };
    // SAFETY: handle com SERVICE_CHANGE_CONFIG; todos os demais campos ficam como estão.
    let r = unsafe {
        ChangeServiceConfigW(
            svc.0,
            ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
            SERVICE_START_TYPE(start.0),
            SERVICE_ERROR(SERVICE_NO_CHANGE),
            PCWSTR::null(),
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
        )
    };
    match r {
        Ok(()) => ItemStatus::Succeeded,
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => {
            failed(FailureKind::AccessDenied, "o Windows negou a alteração")
        }
        Err(e) => failed(
            FailureKind::Other,
            format!("ChangeServiceConfigW falhou: {e}"),
        ),
    }
}

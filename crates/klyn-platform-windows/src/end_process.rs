//! Encerra um processo depois de revalidar tudo: política, e que o PID ainda é do mesmo
//! executável que o usuário viu (o Windows reutiliza PIDs). Sem elevação: se o sistema negar,
//! o resultado é `AccessDenied`, explícito, e nada é forçado.

use klyn_core::plan::{FailureKind, ItemStatus, Operation};
use klyn_core::policy::{Policy, Verdict};
use windows::core::PWSTR;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_INVALID_PARAMETER, HANDLE,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_ACCESS_RIGHTS,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: o handle é válido e só é fechado aqui.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn failed(kind: FailureKind, detail: impl Into<String>) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.into()),
    }
}

fn open_failure(e: &windows::core::Error) -> ItemStatus {
    if e.code() == ERROR_ACCESS_DENIED.to_hresult() {
        failed(
            FailureKind::AccessDenied,
            "o Windows negou o acesso ao processo (pode exigir administrador)",
        )
    } else if e.code() == ERROR_INVALID_PARAMETER.to_hresult() {
        failed(FailureKind::NotFound, "o processo não existe mais")
    } else {
        failed(FailureKind::Other, format!("OpenProcess falhou: {e}"))
    }
}

/// Último componente do caminho, sem diferenciar maiúsculas (nomes de arquivo do Windows).
fn base_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

pub fn end_process_safely(pid: u32, image_name: &str, policy: &Policy) -> ItemStatus {
    let operation = Operation::EndProcess {
        pid,
        image_name: image_name.to_owned(),
    };
    if let Verdict::Deny(reason) = policy.check(&operation) {
        return failed(
            FailureKind::PolicyDenied,
            format!("recusado pela política: {reason:?}"),
        );
    }

    let rights = PROCESS_ACCESS_RIGHTS(PROCESS_QUERY_LIMITED_INFORMATION.0 | PROCESS_TERMINATE.0);
    // SAFETY: parâmetros por valor; o handle devolvido é fechado por `Owned`.
    let handle = match unsafe { OpenProcess(rights, false, pid) } {
        Ok(h) => Owned(h),
        Err(e) => return open_failure(&e),
    };

    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: `buf` e `len` são válidos; `len` é o tamanho de `buf` em u16.
    let query = unsafe {
        QueryFullProcessImageNameW(
            handle.0,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
    };
    if let Err(e) = query {
        return failed(
            FailureKind::Other,
            format!("não foi possível confirmar o executável do processo: {e}"),
        );
    }
    let actual = String::from_utf16_lossy(&buf[..len as usize]);
    if !base_name(&actual).eq_ignore_ascii_case(image_name) {
        return failed(
            FailureKind::TargetChanged,
            "o PID agora pertence a outro executável; nada foi encerrado",
        );
    }

    // Revalida pelo caminho REAL no momento de encerrar: a lista da tela pode estar velha.
    if klyn_core::policy::is_protected_image_path(&actual) {
        return failed(
            FailureKind::PolicyDenied,
            "processo protegido do sistema; nada foi encerrado",
        );
    }

    // SAFETY: `handle` tem PROCESS_TERMINATE e é válido.
    match unsafe { TerminateProcess(handle.0, 1) } {
        Ok(()) => ItemStatus::Succeeded,
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => failed(
            FailureKind::AccessDenied,
            "o Windows negou o encerramento (pode exigir administrador)",
        ),
        Err(e) => failed(FailureKind::Other, format!("TerminateProcess falhou: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::base_name;

    #[test]
    fn base_name_takes_last_component() {
        assert_eq!(base_name(r"C:\Apps\Chrome.exe"), "Chrome.exe");
        assert_eq!(base_name("plain.exe"), "plain.exe");
        assert_eq!(base_name("C:/x/y.exe"), "y.exe");
    }
}

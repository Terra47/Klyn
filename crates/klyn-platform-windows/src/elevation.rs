//! Lado do app (sem privilégio) da elevação: cria o pipe com ACL restrita, inicia o
//! `klyn-helper` com UAC (`runas`) e troca UMA mensagem de pedido e UMA de resposta.
//!
//! O app é o servidor do pipe (cria o pipe antes de lançar o helper, com nome aleatório e
//! `FIRST_PIPE_INSTANCE`), então ninguém consegue "ocupar" o nome antes. O helper é o cliente e
//! confere quem é o servidor.

use crate::identity::current_user_sid_string;
use klyn_core::plan::{ApprovedPlan, PlanResult};
use klyn_elevation::frame::{read_frame, write_frame};
use klyn_elevation::protocol::{RejectReason, Request, Response, PROTOCOL_VERSION};
use klyn_platform::{Elevation, PlatformError};
use std::fs::File;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::sync::mpsc;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_CANCELLED, HANDLE, HLOCAL, WAIT_OBJECT_0,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(60);
/// Tempo máximo à espera da resposta do auxiliar depois de entregar o pedido.
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(120);

/// SDDL do pipe: sem herança (`P`); acesso total só para o usuário atual e para Administradores
/// (o token elevado do helper). Ninguém mais, nem "Todos" nem "Usuários autenticados".
pub fn pipe_sddl(user_sid: &str) -> String {
    format!("D:P(A;;GA;;;{user_sid})(A;;GA;;;BA)")
}

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: handle válido, fechado uma única vez.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn random_name() -> Result<String, PlatformError> {
    let mut bytes = [0u8; 16];
    // SAFETY: `bytes` é um buffer local; o RNG do sistema preenche todo ele.
    let status = unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.is_err() {
        return Err(PlatformError::Os("BCryptGenRandom falhou".into()));
    }
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    Ok(format!("klyn-helper-{hex}"))
}

/// Cria o servidor do pipe com a ACL restrita. Retorna o arquivo (dono do handle) e o SDDL usado.
pub fn create_pipe_server(name: &str) -> Result<File, PlatformError> {
    let sid = current_user_sid_string().map_err(PlatformError::Os)?;
    let sddl: Vec<u16> = pipe_sddl(&sid)
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut sd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: `sddl` terminada em zero; `sd` recebe memória alocada pelo sistema.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl.as_ptr()),
            SDDL_REVISION_1,
            &mut sd,
            None,
        )
    }
    .map_err(|e| PlatformError::Os(format!("SDDL inválido: {e}")))?;

    let attrs = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0,
        bInheritHandle: false.into(),
    };
    let full: Vec<u16> = format!(r"\\.\pipe\{name}")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `full` terminada em zero; `attrs` vive durante a chamada.
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(full.as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            64 * 1024,
            64 * 1024,
            0,
            Some(&attrs),
        )
    };
    // SAFETY: memória alocada pelo sistema para o descritor; liberada uma única vez.
    let _ = unsafe { LocalFree(Some(HLOCAL(sd.0))) };

    if handle.is_invalid() {
        return Err(PlatformError::Os(format!(
            "CreateNamedPipeW falhou: {}",
            windows::core::Error::from_thread()
        )));
    }
    // SAFETY: `handle` é válido e passa a pertencer ao `File`, que o fecha.
    Ok(unsafe { File::from_raw_handle(handle.0) })
}

fn launch_helper(pipe_name: &str) -> Result<Owned, PlatformError> {
    let exe = std::env::current_exe().map_err(|e| PlatformError::Os(e.to_string()))?;
    let helper = exe
        .parent()
        .ok_or_else(|| PlatformError::Helper("sem pasta do executável".into()))?
        .join("klyn-helper.exe");
    if !helper.is_file() {
        return Err(PlatformError::Helper(format!(
            "klyn-helper.exe não encontrado ao lado do aplicativo ({})",
            helper.display()
        )));
    }
    let file: Vec<u16> = helper
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params: Vec<u16> = format!("--pipe {pipe_name} --server-pid {}", std::process::id())
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: `info` preenchido; as strings vivem durante a chamada.
    if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
        return if e.code() == ERROR_CANCELLED.to_hresult() {
            Err(PlatformError::ElevationDeclined)
        } else {
            Err(PlatformError::Helper(format!(
                "ShellExecuteExW falhou: {e}"
            )))
        };
    }
    if info.hProcess.is_invalid() {
        return Err(PlatformError::Helper("sem handle do processo".into()));
    }
    Ok(Owned(info.hProcess))
}

pub struct WindowsElevation;

impl Elevation for WindowsElevation {
    fn execute(
        &self,
        plan: &ApprovedPlan,
        strongly_confirmed: &[u32],
    ) -> klyn_platform::Result<PlanResult> {
        let name = random_name()?;
        let mut pipe = create_pipe_server(&name)?;
        let helper = launch_helper(&name)?;

        // Espera a conexão numa thread; se o helper morrer antes, destrava conectando nós mesmos.
        let raw = pipe.as_raw_handle() as usize;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            // SAFETY: o handle pertence ao `pipe`, que vive até esta thread terminar
            // (a função só retorna depois de receber o resultado ou de destravar a thread).
            let r = unsafe { ConnectNamedPipe(HANDLE(raw as *mut _), None) };
            let _ = tx.send(r.is_ok() || is_already_connected());
        });

        let deadline = std::time::Instant::now() + CONNECT_TIMEOUT;
        let connected = loop {
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(ok) => break ok,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    // SAFETY: handle do processo válido (dono: `helper`).
                    let exited = unsafe { WaitForSingleObject(helper.0, 0) } == WAIT_OBJECT_0;
                    if exited || std::time::Instant::now() > deadline {
                        // Destrava a thread conectando ao próprio pipe.
                        let _ = std::fs::OpenOptions::new()
                            .read(true)
                            .write(true)
                            .open(format!(r"\\.\pipe\{name}"));
                        let _ = rx.recv_timeout(Duration::from_secs(2));
                        return Err(PlatformError::Helper(
                            "o auxiliar não conectou ao canal".into(),
                        ));
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break false,
            }
        };
        if !connected {
            return Err(PlatformError::Helper("falha ao aceitar o auxiliar".into()));
        }

        let request = Request {
            version: PROTOCOL_VERSION,
            requesting_user: crate::identity::process_user_name(std::process::id())
                .map_err(PlatformError::Os)?,
            client_pid: std::process::id(),
            plan: plan.plan().clone(),
            strongly_confirmed: strongly_confirmed.to_vec(),
        };

        // Uma mensagem de pedido, uma de resposta. O helper encerra o canal ao terminar; se ele
        // morrer no meio, a leitura falha e o erro é devolvido (nunca um sucesso inventado).
        write_frame(&mut pipe, &request).map_err(|e| PlatformError::Helper(e.to_string()))?;
        // A leitura roda em outra thread para ter limite de tempo: um auxiliar travado não pode
        // prender o app (o auxiliar elevado não pode ser encerrado daqui; a thread some quando ele sair).
        let (reply_tx, reply_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = reply_tx.send(read_frame::<_, Response>(&mut pipe));
        });
        let response: Response = match reply_rx.recv_timeout(RESPONSE_TIMEOUT) {
            Ok(r) => r.map_err(|e| PlatformError::Helper(e.to_string()))?,
            Err(_) => {
                return Err(PlatformError::Helper(
                    "o auxiliar não respondeu a tempo; nada foi confirmado".into(),
                ))
            }
        };

        match response {
            Response::Completed { plan_id, items } => {
                if plan_id != plan.plan().id() {
                    return Err(PlatformError::Helper("resposta de outro plano".into()));
                }
                PlanResult::new(plan, items)
                    .map_err(|e| PlatformError::Helper(format!("resposta inconsistente: {e}")))
            }
            Response::Rejected { reason, .. } => Err(PlatformError::Helper(match reason {
                RejectReason::PolicyDenied { item_ids } => {
                    format!("o auxiliar recusou itens pelas políticas: {item_ids:?}")
                }
                RejectReason::NeedsStrongConfirmation { item_ids } => {
                    format!("faltou confirmação reforçada: {item_ids:?}")
                }
                RejectReason::UnsupportedVersion { got, expected } => {
                    format!("versão do protocolo incompatível ({got} ≠ {expected})")
                }
                RejectReason::IdentityMismatch => "identidade do usuário não confere".into(),
                RejectReason::Malformed => "pedido malformado".into(),
            })),
        }
    }
}

fn is_already_connected() -> bool {
    // ERROR_PIPE_CONNECTED (535): o cliente conectou antes do ConnectNamedPipe; é sucesso.
    windows::core::Error::from_thread().code()
        == windows::Win32::Foundation::ERROR_PIPE_CONNECTED.to_hresult()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sddl_grants_only_user_and_administrators() {
        let s = pipe_sddl("S-1-5-21-1-2-3-1001");
        assert!(s.starts_with("D:P"), "DACL protegida, sem herança");
        assert_eq!(s.matches("(A;").count(), 2, "exatamente duas permissões");
        assert!(s.contains(";;;S-1-5-21-1-2-3-1001)"));
        assert!(s.contains(";;;BA)"));
        for forbidden in [";;;WD)", ";;;AU)", ";;;BU)", ";;;AN)", ";;;IU)"] {
            assert!(!s.contains(forbidden), "SDDL não pode conter {forbidden}");
        }
    }
}

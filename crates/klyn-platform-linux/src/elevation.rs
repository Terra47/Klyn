//! Elevação no Linux: o app cria um soquete Unix só dele em `$XDG_RUNTIME_DIR`, inicia o
//! `klyn-helper` por `pkexec` (polkit pede a senha) e troca com ele UM plano tipado. Sem
//! `pkexec`, sem agente de autenticação ou com o auxiliar numa pasta que o usuário pode
//! alterar, a elevação falha de forma explícita e nada é executado.

use klyn_core::plan::{ApprovedPlan, PlanResult};
use klyn_elevation::frame::{read_frame, write_frame};
use klyn_elevation::protocol::{RejectReason, Request, Response, PROTOCOL_VERSION};
use klyn_platform::{Elevation, PlatformError};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(120);
pub const HELPER_NAME: &str = "klyn-helper";
pub const SERVER_NAME: &str = "klyn-desktop";

/// Usuário do processo `pid` (dono de `/proc/<pid>`).
pub fn uid_of_pid(pid: u32) -> Option<u32> {
    std::fs::metadata(format!("/proc/{pid}"))
        .ok()
        .map(|m| m.uid())
}

/// (nome, pasta pessoal) do uid, lidos de `/etc/passwd`.
pub fn passwd_entry(uid: u32) -> Option<(String, String)> {
    parse_passwd(&std::fs::read_to_string("/etc/passwd").ok()?, uid)
}

pub fn parse_passwd(passwd: &str, uid: u32) -> Option<(String, String)> {
    passwd.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() >= 6 && f[2].parse::<u32>().ok() == Some(uid))
            .then(|| (f[0].to_owned(), f[5].to_owned()))
    })
}

/// O arquivo e todas as pastas acima pertencem ao root e não são graváveis por outros: só então
/// o `pkexec` pode executá-lo sem que um processo do usuário troque o binário no meio.
pub fn root_trusted(path: &Path) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
        return Err(format!(
            "{} não é exclusivo do administrador",
            path.display()
        ));
    }
    crate::admin::ancestors_are_root_only(path)
}

/// Explica por que o administrador não está disponível e como ter essa função: o auxiliar só
/// roda quando pertence ao root, o que não vale para AppImage nem para a instalação do launcher.
pub fn unavailable_message(detail: &str) -> String {
    let how = if std::env::var_os("APPIMAGE").is_some() {
        "Esta cópia é um AppImage, que roda sem instalação e por isso não pode pedir administrador."
    } else {
        "Esta cópia não foi instalada por um pacote do sistema."
    };
    format!(
        "{how} Limpar caches do sistema, mudar serviços e desinstalar pacotes exigem o Klyn instalado pelo pacote da distribuição (.deb, .rpm, AUR) ou por `sudo ./install.sh --system`. Nada foi alterado. Detalhe: {detail}"
    )
}

fn helper_path() -> Result<PathBuf, PlatformError> {
    let exe = std::env::current_exe().map_err(|e| PlatformError::Os(e.to_string()))?;
    let helper = exe
        .parent()
        .ok_or_else(|| PlatformError::Helper("sem pasta do executável".into()))?
        .join(HELPER_NAME);
    if !helper.is_file() {
        return Err(PlatformError::Helper(unavailable_message(&format!(
            "{HELPER_NAME} não encontrado ao lado do aplicativo ({})",
            helper.display()
        ))));
    }
    root_trusted(&helper).map_err(|why| PlatformError::Helper(unavailable_message(&why)))?;
    Ok(helper)
}

fn random_hex() -> Result<String, PlatformError> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| PlatformError::Os(format!("/dev/urandom: {e}")))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Caminho aceito para o soquete: `/run/user/<uid>/klyn-helper-<32 hex>.sock`.
pub fn valid_socket_path(path: &str, uid: u32) -> bool {
    let prefix = format!("/run/user/{uid}/klyn-helper-");
    path.strip_prefix(&prefix)
        .and_then(|rest| rest.strip_suffix(".sock"))
        .is_some_and(|hex| {
            hex.len() == 32
                && hex
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        })
}

pub struct LinuxElevation;

impl Elevation for LinuxElevation {
    fn execute(
        &self,
        plan: &ApprovedPlan,
        strongly_confirmed: &[u32],
    ) -> klyn_platform::Result<PlanResult> {
        let helper = helper_path()?;
        if crate::cmd::find("pkexec").is_none() {
            return Err(PlatformError::Helper(
                "o pkexec (polkit) não está instalado neste sistema".into(),
            ));
        }
        let uid = uid_of_pid(std::process::id())
            .ok_or_else(|| PlatformError::Os("uid do processo desconhecido".into()))?;
        let socket = PathBuf::from(format!(
            "/run/user/{uid}/klyn-helper-{}.sock",
            random_hex()?
        ));
        let listener =
            UnixListener::bind(&socket).map_err(|e| PlatformError::Os(format!("soquete: {e}")))?;
        let _guard = RemoveOnDrop(socket.clone());
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| PlatformError::Os(e.to_string()))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| PlatformError::Os(e.to_string()))?;

        let pkexec = crate::cmd::find("pkexec").unwrap_or_default();
        let mut child = Command::new(pkexec)
            .arg(&helper)
            .args(["--socket"])
            .arg(&socket)
            .args(["--server-pid", &std::process::id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| PlatformError::Helper(format!("pkexec: {e}")))?;

        let deadline = Instant::now() + CONNECT_TIMEOUT;
        let mut stream = loop {
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if let Ok(Some(status)) = child.try_wait() {
                        // pkexec: 126 = não autorizado ou cancelado; 127 = não foi possível autenticar.
                        return Err(match status.code() {
                            Some(126) => PlatformError::ElevationDeclined,
                            Some(127) => PlatformError::Helper(
                                "não foi possível autenticar (sem agente do polkit na sessão?)"
                                    .into(),
                            ),
                            _ => PlatformError::Helper(
                                "o auxiliar terminou antes de conectar".into(),
                            ),
                        });
                    }
                    if Instant::now() > deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(PlatformError::Helper(
                            "o auxiliar não conectou ao canal".into(),
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => return Err(PlatformError::Os(format!("accept: {e}"))),
            }
        };
        stream
            .set_nonblocking(false)
            .map_err(|e| PlatformError::Os(e.to_string()))?;
        stream
            .set_read_timeout(Some(Duration::from_secs(300)))
            .map_err(|e| PlatformError::Os(e.to_string()))?;

        let (user, _) = passwd_entry(uid)
            .ok_or_else(|| PlatformError::Os("usuário sem entrada em /etc/passwd".into()))?;
        let request = Request {
            version: PROTOCOL_VERSION,
            requesting_user: user,
            client_pid: std::process::id(),
            plan: plan.plan().clone(),
            strongly_confirmed: strongly_confirmed.to_vec(),
        };
        write_frame(&mut stream, &request).map_err(|e| PlatformError::Helper(e.to_string()))?;
        let response: Response =
            read_frame(&mut stream).map_err(|e| PlatformError::Helper(e.to_string()))?;
        let _ = child.wait();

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

struct RemoveOnDrop(PathBuf);
impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwd_parsing() {
        let p = "root:x:0:0:root:/root:/bin/bash\nana:x:1000:1000:Ana,,,:/home/ana:/bin/zsh\n";
        assert_eq!(
            parse_passwd(p, 1000),
            Some(("ana".into(), "/home/ana".into()))
        );
        assert_eq!(parse_passwd(p, 0).unwrap().1, "/root");
        assert_eq!(parse_passwd(p, 5), None);
    }

    #[test]
    fn socket_path_must_be_the_exact_shape() {
        let ok = format!("/run/user/1000/klyn-helper-{}.sock", "ab".repeat(16));
        assert!(valid_socket_path(&ok, 1000));
        assert!(!valid_socket_path(&ok, 1001));
        assert!(!valid_socket_path("/tmp/klyn-helper-aa.sock", 1000));
        assert!(!valid_socket_path(
            &format!("/run/user/1000/../x/klyn-helper-{}.sock", "ab".repeat(16)),
            1000
        ));
        assert!(!valid_socket_path(
            &format!("/run/user/1000/klyn-helper-{}.sock", "AB".repeat(16)),
            1000
        ));
    }

    #[test]
    fn unavailable_message_says_how_to_get_admin_features() {
        let m = unavailable_message("x");
        assert!(m.contains("pacote da distribuição"));
        assert!(m.contains("Nada foi alterado"));
    }

    #[test]
    fn own_process_has_a_uid() {
        assert!(uid_of_pid(std::process::id()).is_some());
    }
}

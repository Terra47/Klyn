use crate::linux_executor::LinuxExecutor;
use klyn_core::policy::{Policy, PolicyContext};
use klyn_elevation::frame::{read_frame, write_frame};
use klyn_elevation::protocol::{RejectReason, Request, Response};
use klyn_elevation::run_request;
use klyn_platform_linux::elevation::{passwd_entry, uid_of_pid, valid_socket_path, SERVER_NAME};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::ExitCode;

struct Args {
    socket: String,
    server_pid: u32,
}

/// Aceita exatamente `--socket CAMINHO --server-pid PID`; qualquer outra coisa é recusada.
fn parse_args() -> Result<Args, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [s, socket, p, pid] = args.as_slice() else {
        return Err("uso: klyn-helper --socket CAMINHO --server-pid PID".into());
    };
    if s != "--socket" || p != "--server-pid" {
        return Err("argumentos inválidos".into());
    }
    let server_pid = pid.parse::<u32>().map_err(|_| "pid inválido".to_string())?;
    Ok(Args {
        socket: socket.clone(),
        server_pid,
    })
}

/// O `pkexec` informa quem pediu em `PKEXEC_UID`; é a identidade em que o auxiliar confia.
fn invoking_uid() -> Result<u32, String> {
    std::env::var("PKEXEC_UID")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|u| *u != 0)
        .ok_or_else(|| "o auxiliar só roda pelo pkexec, a pedido de um usuário comum".to_string())
}

fn verify_server(args: &Args, uid: u32) -> Result<(), String> {
    if uid_of_pid(args.server_pid) != Some(uid) {
        return Err("o processo do app não pertence a quem pediu a elevação".into());
    }
    if !valid_socket_path(&args.socket, uid) {
        return Err("caminho de soquete recusado".into());
    }
    let meta = std::fs::symlink_metadata(&args.socket).map_err(|e| e.to_string())?;
    if !meta.file_type().is_socket() || meta.uid() != uid {
        return Err("o soquete não é do usuário que pediu".into());
    }
    let image = std::fs::read_link(format!("/proc/{}/exe", args.server_pid))
        .map_err(|e| format!("executável do app: {e}"))?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let same_dir = image.parent() == me.parent();
    let same_name = image
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == SERVER_NAME);
    if !(same_dir && same_name) {
        return Err("o servidor do soquete não é o aplicativo Klyn instalado".into());
    }
    Ok(())
}

pub fn run() -> ExitCode {
    match try_run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("klyn-helper: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn try_run() -> Result<(), String> {
    let args = parse_args()?;
    let uid = invoking_uid()?;
    verify_server(&args, uid)?;
    let (user, home) = passwd_entry(uid).ok_or("usuário sem entrada em /etc/passwd")?;
    let mut stream = UnixStream::connect(Path::new(&args.socket))
        .map_err(|e| format!("não foi possível conectar: {e}"))?;
    let request: Request = read_frame(&mut stream).map_err(|e| e.to_string())?;

    if request.client_pid != args.server_pid || request.requesting_user != user {
        let response = Response::Rejected {
            plan_id: Some(request.plan.id()),
            reason: RejectReason::IdentityMismatch,
        };
        write_frame(&mut stream, &response).map_err(|e| e.to_string())?;
        return Ok(());
    }

    let executor = LinuxExecutor {
        policy: Policy::new(PolicyContext {
            current_user: user,
            own_pid: request.client_pid,
        })
        .with_home(&home),
    };
    let response = run_request(request, &executor);
    write_frame(&mut stream, &response).map_err(|e| e.to_string())?;
    Ok(())
}

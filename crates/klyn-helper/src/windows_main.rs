use crate::executor::WindowsExecutor;
use klyn_core::policy::{Policy, PolicyContext};
use klyn_elevation::frame::{read_frame, write_frame};
use klyn_elevation::protocol::{RejectReason, Request, Response};
use klyn_elevation::run_request;
use klyn_platform_windows::identity::{process_image_path, process_user_name};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::process::ExitCode;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;

const SERVER_EXE: &str = "klyn-desktop.exe";

struct Args {
    pipe: String,
    server_pid: u32,
}

/// Aceita exatamente `--pipe NOME --server-pid PID`; qualquer outra coisa é recusada.
fn parse_args() -> Result<Args, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [p, pipe, s, pid] = args.as_slice() else {
        return Err("uso: klyn-helper --pipe NOME --server-pid PID".into());
    };
    if p != "--pipe" || s != "--server-pid" {
        return Err("argumentos inválidos".into());
    }
    let valid = pipe.starts_with("klyn-helper-")
        && pipe.len() <= 64
        && pipe
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return Err("nome de pipe inválido".into());
    }
    let server_pid = pid.parse::<u32>().map_err(|_| "pid inválido".to_string())?;
    Ok(Args {
        pipe: pipe.clone(),
        server_pid,
    })
}

/// Confere que o servidor do pipe é o `klyn-desktop.exe` instalado ao lado deste executável.
fn verify_server(pipe: &std::fs::File, expected_pid: u32) -> Result<(), String> {
    let mut actual = 0u32;
    // SAFETY: o handle pertence a `pipe`, vivo durante a chamada; `actual` é local.
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle().cast()), &mut actual) }
        .map_err(|e| format!("GetNamedPipeServerProcessId falhou: {e}"))?;
    if actual != expected_pid {
        return Err("o servidor do pipe não é o processo esperado".into());
    }

    let image = process_image_path(actual)?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let same_dir = Path::new(&image).parent() == me.parent();
    let same_name = Path::new(&image)
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case(SERVER_EXE));
    if !(same_dir && same_name) {
        return Err("o servidor do pipe não é o aplicativo Klyn instalado".into());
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
    let mut pipe = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\pipe\{}", args.pipe))
        .map_err(|e| format!("não foi possível abrir o pipe: {e}"))?;
    verify_server(&pipe, args.server_pid)?;

    let request: Request = read_frame(&mut pipe).map_err(|e| e.to_string())?;

    // O usuário do pedido precisa ser o dono do processo que nos iniciou. Sem isso, um cliente
    // poderia pedir ao helper para agir sobre o perfil de outra pessoa.
    let owner = process_user_name(args.server_pid)?;
    if request.client_pid != args.server_pid
        || !owner.eq_ignore_ascii_case(&request.requesting_user)
    {
        let response = Response::Rejected {
            plan_id: Some(request.plan.id()),
            reason: RejectReason::IdentityMismatch,
        };
        write_frame(&mut pipe, &response).map_err(|e| e.to_string())?;
        return Ok(());
    }

    let executor = WindowsExecutor {
        policy: Policy::new(PolicyContext {
            current_user: request.requesting_user.clone(),
            own_pid: request.client_pid,
        }),
    };
    let response = run_request(request, &executor);
    write_frame(&mut pipe, &response).map_err(|e| e.to_string())?;
    Ok(())
}

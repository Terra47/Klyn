//! Execução de programas do próprio sistema em modo usuário: caminho fixo (procurado só em
//! pastas do sistema), argumentos fixos, sem shell, idioma neutro e tempo limite.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const DIRS: &[&str] = &["/usr/bin", "/bin", "/usr/sbin", "/sbin", "/usr/local/bin"];

/// Caminho de um programa nas pastas do sistema, se estiver instalado.
pub fn find(name: &str) -> Option<String> {
    DIRS.iter()
        .map(|d| format!("{d}/{name}"))
        .find(|p| Path::new(p).is_file())
}

/// Roda `name args...` e devolve a saída padrão se terminou com sucesso dentro do prazo.
pub fn run(name: &str, args: &[&str], timeout: Duration) -> Option<String> {
    run_env(name, args, &[], timeout)
}

/// Como `run`, com variáveis de ambiente extras fixas.
pub fn run_env(
    name: &str,
    args: &[&str],
    env: &[(&str, &str)],
    timeout: Duration,
) -> Option<String> {
    run_inner(name, args, env, timeout, false)
}

/// Como `run`, mas devolve a saída mesmo quando o programa sai com erro. Serve para comandos
/// como `dpkg-query -S`, que listam o que acharam e saem com erro se um dos caminhos não existe.
pub fn run_lenient(name: &str, args: &[&str], timeout: Duration) -> Option<String> {
    run_inner(name, args, &[], timeout, true)
}

fn run_inner(
    name: &str,
    args: &[&str],
    env: &[(&str, &str)],
    timeout: Duration,
    accept_failure: bool,
) -> Option<String> {
    let exe = find(name)?;
    let mut cmd = Command::new(exe);
    cmd.args(args).envs(env.iter().copied());
    // No AppImage, as bibliotecas empacotadas do Klyn não podem valer para os programas do sistema.
    if std::env::var_os("APPDIR").is_some() {
        cmd.env_remove("LD_LIBRARY_PATH").env_remove("LD_PRELOAD");
    }
    let mut child = cmd
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let buf = reader.join().ok()?;
    (accept_failure || status.success()).then(|| String::from_utf8_lossy(&buf).into_owned())
}

pub const SHORT: Duration = Duration::from_secs(10);
pub const LONG: Duration = Duration::from_secs(30);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_and_times_out() {
        assert_eq!(run("echo", &["oi"], SHORT).as_deref(), Some("oi\n"));
        assert!(run("sleep", &["5"], Duration::from_millis(100)).is_none());
        assert!(run("programa-que-nao-existe", &[], SHORT).is_none());
    }
}

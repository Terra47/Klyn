//! Leitor do Log de Eventos usando o `wevtutil.exe` do próprio Windows (System32), com
//! argumentos fixos, sem shell e sem janela. Somente leitura.

use crate::evtxml::parse_events;
use klyn_platform::model::EventRecord;
use klyn_platform::{EventLogSource, PlatformError};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const TIMEOUT: Duration = Duration::from_secs(20);
/// Sete dias em milissegundos.
const QUERY: &str =
    "*[System[(Level=1 or Level=2) and TimeCreated[timediff(@SystemTime) <= 604800000]]]";
/// Limite de saída lida por log (proteção contra resposta enorme).
const MAX_OUTPUT: u64 = 8 * 1024 * 1024;

#[derive(Debug, Default)]
pub struct WindowsEventLog;

fn wevtutil() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(root).join("System32").join("wevtutil.exe")
}

fn query(log: &str) -> Result<String, PlatformError> {
    let mut child = Command::new(wevtutil())
        .args([
            "qe",
            log,
            &format!("/q:{QUERY}"),
            "/c:200",
            "/rd:true",
            "/f:xml",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| PlatformError::Os(format!("wevtutil: {e}")))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| PlatformError::Os("wevtutil".into()))?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = (&mut stdout).take(MAX_OUTPUT).read_to_end(&mut buf);
        buf
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let bytes = reader.join().unwrap_or_default();
                if !status.success() && bytes.is_empty() {
                    // Sem permissão para ler o log ou log inexistente: trata como vazio.
                    return Ok(String::new());
                }
                return Ok(String::from_utf8_lossy(&bytes).into_owned());
            }
            Ok(None) if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(PlatformError::Os(
                    "tempo esgotado lendo o log de eventos".into(),
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(PlatformError::Os(format!("wevtutil: {e}"))),
        }
    }
}

impl EventLogSource for WindowsEventLog {
    fn critical_events(&self) -> klyn_platform::Result<Vec<EventRecord>> {
        let mut all = Vec::new();
        for log in ["System", "Application"] {
            all.extend(parse_events(log, &query(log)?));
        }
        Ok(all)
    }
}

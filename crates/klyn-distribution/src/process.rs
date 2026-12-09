//! Detecção e fechamento do processo do Klyn, sem privilégios.

use std::process::Command;
use std::time::{Duration, Instant};

/// Nomes de arquivo que o aplicativo pode ter dentro do pacote, do preferido ao alternativo.
#[cfg(windows)]
pub const APP_EXECUTABLES: &[&str] = &["Klyn.exe", "klyn-desktop.exe"];
#[cfg(not(windows))]
pub const APP_EXECUTABLES: &[&str] = &["Klyn", "klyn-desktop"];

pub trait AppProcess {
    fn is_running(&self) -> bool;
    /// Pede o fechamento normal (equivale a fechar a janela). Não força o encerramento.
    fn request_close(&self);
}

/// Consulta os processos do usuário pelo nome do executável.
pub struct SystemProcess;

#[cfg(windows)]
fn hidden(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}

impl AppProcess for SystemProcess {
    #[cfg(windows)]
    fn is_running(&self) -> bool {
        let out = hidden(Command::new("tasklist").args(["/FO", "CSV", "/NH"])).output();
        let Ok(out) = out else { return false };
        let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
        APP_EXECUTABLES
            .iter()
            .any(|name| text.contains(&format!("\"{}\"", name.to_lowercase())))
    }

    #[cfg(not(windows))]
    fn is_running(&self) -> bool {
        APP_EXECUTABLES.iter().any(|name| {
            Command::new("pgrep")
                .args(["-x", name])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        })
    }

    #[cfg(windows)]
    fn request_close(&self) {
        for name in APP_EXECUTABLES {
            let _ = hidden(Command::new("taskkill").args(["/IM", name])).output();
        }
    }

    #[cfg(not(windows))]
    fn request_close(&self) {
        for name in APP_EXECUTABLES {
            let _ = Command::new("pkill").args(["-x", name]).output();
        }
    }
}

/// Pede o fechamento e espera até `timeout`. `true` se o processo terminou.
pub fn close_and_wait(process: &dyn AppProcess, timeout: Duration, poll: Duration) -> bool {
    if !process.is_running() {
        return true;
    }
    process.request_close();
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        std::thread::sleep(poll);
        if !process.is_running() {
            return true;
        }
    }
    !process.is_running()
}

#[cfg(test)]
pub(crate) mod fake {
    use super::AppProcess;
    use std::cell::Cell;

    /// Processo simulado: fecha quando recebe o pedido, a menos que `stubborn`.
    pub struct Fake {
        pub running: Cell<bool>,
        pub stubborn: bool,
        pub close_requests: Cell<u32>,
    }

    impl Fake {
        pub fn new(running: bool, stubborn: bool) -> Self {
            Fake {
                running: Cell::new(running),
                stubborn,
                close_requests: Cell::new(0),
            }
        }
    }

    impl AppProcess for Fake {
        fn is_running(&self) -> bool {
            self.running.get()
        }
        fn request_close(&self) {
            self.close_requests.set(self.close_requests.get() + 1);
            if !self.stubborn {
                self.running.set(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Fake;
    use super::*;

    #[test]
    fn closes_a_cooperative_process_and_gives_up_on_a_stubborn_one() {
        let ms = Duration::from_millis(1);
        let polite = Fake::new(true, false);
        assert!(close_and_wait(&polite, Duration::from_millis(50), ms));
        assert_eq!(polite.close_requests.get(), 1);
        let idle = Fake::new(false, false);
        assert!(close_and_wait(&idle, Duration::from_millis(50), ms));
        assert_eq!(idle.close_requests.get(), 0);
        let stubborn = Fake::new(true, true);
        assert!(!close_and_wait(&stubborn, Duration::from_millis(20), ms));
    }
}

//! `klyn-helper`: auxiliar elevado. Iniciado com elevação por operação (UAC no Windows, `pkexec`
//! no Linux), recebe UM plano tipado, revalida com as políticas do núcleo, executa item a item,
//! devolve o resultado e encerra.

#[cfg(windows)]
mod executor;
#[cfg(target_os = "linux")]
mod linux_executor;
#[cfg(target_os = "linux")]
mod linux_main;
#[cfg(windows)]
mod windows_main;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows_main::run()
}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    linux_main::run()
}

#[cfg(not(any(windows, target_os = "linux")))]
fn main() -> std::process::ExitCode {
    eprintln!("klyn-helper só funciona no Windows e no Linux");
    std::process::ExitCode::from(2)
}

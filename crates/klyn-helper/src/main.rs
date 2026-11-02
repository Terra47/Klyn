//! `klyn-helper`: auxiliar elevado. Iniciado com UAC por operação, recebe UM plano tipado pelo
//! pipe, revalida com as políticas do núcleo, executa item a item, devolve o resultado e encerra.
//!
//! Só existe no Windows; em outras plataformas o binário apenas recusa executar.

#[cfg(windows)]
mod executor;
#[cfg(windows)]
mod windows_main;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows_main::run()
}

#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    eprintln!("klyn-helper só funciona no Windows");
    std::process::ExitCode::from(2)
}

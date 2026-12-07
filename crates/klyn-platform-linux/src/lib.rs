//! Adaptador Linux das portas de `klyn-platform`: métricas e processos lidos de `/proc`.
//! Somente leitura, sem dependências externas. O que o sistema não informa vira
//! `Unavailable`/`Denied`, nunca um número inventado.
//!
//! Ainda não implementado nesta fase: volumes (precisa de `statvfs`), temperaturas (hwmon),
//! serviços (systemd), aplicativos e elevação (polkit).

pub mod parse;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{LinuxMetrics, LinuxProcesses};

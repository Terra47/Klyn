//! Adaptador Linux das portas de `klyn-platform`: métricas e processos lidos de `/proc`.
//! Somente leitura, sem dependências externas. O que o sistema não informa vira
//! `Unavailable`/`Denied`, nunca um número inventado.
//!
//! Volumes vêm do `df` do sistema (sem dependência nova). Ainda não implementado: temperaturas
//! (hwmon), inicialização, serviços (systemd), aplicativos e elevação (polkit); esses pedem
//! ampliar os modelos de `klyn-platform`, que hoje têm nomes e opções do Windows.

pub mod parse;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{LinuxMetrics, LinuxProcesses};

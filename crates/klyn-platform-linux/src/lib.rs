//! Adaptador Linux das portas de `klyn-platform`. Somente leitura em modo usuário: `/proc`,
//! `/sys` e, quando já instalados, programas do próprio sistema com caminho e argumentos fixos.
//! O que o sistema não informa vira `Unavailable`/`Denied`, nunca um número inventado.
//! Nenhum driver de kernel é usado nem carregado.

pub mod iorates;
pub mod parse;

#[cfg(target_os = "linux")]
pub mod admin;
#[cfg(target_os = "linux")]
mod apps;
#[cfg(target_os = "linux")]
mod autostart;
#[cfg(target_os = "linux")]
mod cmd;
#[cfg(target_os = "linux")]
pub mod elevation;
#[cfg(target_os = "linux")]
pub(crate) mod fs;
#[cfg(target_os = "linux")]
mod gpuproc;
#[cfg(target_os = "linux")]
mod journal;
#[cfg(target_os = "linux")]
pub mod mangohud;
#[cfg(target_os = "linux")]
mod nvme_ioctl;
#[cfg(target_os = "linux")]
mod nvml;
#[cfg(target_os = "linux")]
mod power_profile;
#[cfg(target_os = "linux")]
pub mod session;
#[cfg(target_os = "linux")]
mod smart;
#[cfg(target_os = "linux")]
mod systemd;
#[cfg(target_os = "linux")]
mod x11;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod sysfs;
#[cfg(target_os = "linux")]
pub use apps::LinuxApps;
#[cfg(target_os = "linux")]
pub use autostart::{set_startup_enabled, LinuxStartup};
#[cfg(target_os = "linux")]
pub use elevation::LinuxElevation;
#[cfg(target_os = "linux")]
pub use fs::{delete_path_safely, prune_orphan_trashinfo, recycle_path_safely, LinuxScanner};
#[cfg(target_os = "linux")]
pub use gpuproc::{GpuProcess, GpuProcessReading, LinuxGpuProcesses};
#[cfg(target_os = "linux")]
pub use iorates::{IoReading, LinuxIoRates};
#[cfg(target_os = "linux")]
pub use journal::LinuxJournal;
#[cfg(target_os = "linux")]
pub use linux::{LinuxMetrics, LinuxProcesses};
#[cfg(target_os = "linux")]
pub use sysfs::{
    LinuxBattery, LinuxDiskHealth, LinuxGpu, LinuxHardware, LinuxMemoryDetail, LinuxTemperature,
};
#[cfg(target_os = "linux")]
pub use systemd::LinuxServices;

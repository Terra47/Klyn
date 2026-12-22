//! Adaptador Windows das portas de `klyn-platform`.
//!
//! A conversão de valores brutos em `Metric` (módulo `convert`) é independente de SO e testada
//! em qualquer plataforma. A leitura via PDH (módulo `pdh`) só compila no Windows.

pub mod convert;
pub mod evtxml;
pub mod tempparse;

pub use klyn_platform::DiskQuarantine;

#[cfg(windows)]
mod pdh;

#[cfg(windows)]
pub use pdh::WindowsMetrics;

#[cfg(windows)]
mod sysinfo;

#[cfg(windows)]
mod processes;
#[cfg(windows)]
pub use processes::WindowsProcesses;

#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod publisher;
#[cfg(windows)]
mod registry;

#[cfg(windows)]
pub mod fps_etw;
#[cfg(windows)]
pub mod rtss;
#[cfg(windows)]
mod run_as_admin;
#[cfg(windows)]
pub mod schedule;
#[cfg(windows)]
pub use run_as_admin::{run_as_admin_enabled, set_run_as_admin};
#[cfg(windows)]
mod startup;
#[cfg(windows)]
pub use apps::{uninstall_app_safely, WindowsApps};
#[cfg(windows)]
pub use startup::{set_machine_startup_enabled, set_startup_enabled, WindowsStartup};

#[cfg(windows)]
mod services;
#[cfg(windows)]
pub use services::WindowsServices;

#[cfg(windows)]
mod fs;
#[cfg(windows)]
pub use fs::WindowsScanner;

#[cfg(windows)]
mod end_process;
#[cfg(windows)]
pub use end_process::end_process_safely;
#[cfg(windows)]
mod service_config;
#[cfg(windows)]
pub use service_config::set_service_start_mode_safely;
#[cfg(windows)]
mod restore_point;

#[cfg(windows)]
mod recycle;
#[cfg(windows)]
pub use recycle::recycle_path_safely;

#[cfg(windows)]
pub use restore_point::create_restore_point_safely;
#[cfg(windows)]
mod safe_delete;
#[cfg(windows)]
pub use safe_delete::delete_path_safely;

#[cfg(windows)]
pub mod identity;

#[cfg(windows)]
mod elevation;
#[cfg(windows)]
pub use elevation::{create_pipe_server, pipe_sddl, WindowsElevation};

#[cfg(windows)]
mod gpu;
#[cfg(windows)]
pub mod gpu_processes;
#[cfg(windows)]
mod memory_detail;
#[cfg(windows)]
mod ntmem;
#[cfg(windows)]
pub use gpu::WindowsGpu;
#[cfg(windows)]
pub use memory_detail::WindowsMemoryDetail;

#[cfg(windows)]
mod com;
#[cfg(windows)]
mod disk_health;

#[cfg(windows)]
mod hardware;
#[cfg(windows)]
mod msix;
#[cfg(windows)]
mod tasks;
#[cfg(windows)]
pub use disk_health::WindowsDiskHealth;

#[cfg(windows)]
pub use hardware::WindowsHardware;

#[cfg(windows)]
mod eventlog;
#[cfg(windows)]
pub use eventlog::WindowsEventLog;

#[cfg(windows)]
mod battery;
#[cfg(windows)]
pub use battery::WindowsBattery;

#[cfg(windows)]
mod windows_open;
#[cfg(windows)]
pub use windows_open::{open_folder_of, open_https_page, visible_window_pids};

#[cfg(windows)]
mod temperature;
#[cfg(windows)]
pub use temperature::WindowsTemperature;

#[cfg(windows)]
pub mod focus;

#[cfg(windows)]
pub mod procctl;

#[cfg(windows)]
mod iorates;
#[cfg(windows)]
pub use iorates::{IoReading, WindowsIoRates};

#[cfg(windows)]
pub mod toast;

//! Tipos de dados trocados nas portas. Sem dependência de SO.

use serde::{Deserialize, Serialize};

/// Valor que o sistema pode negar ou não ter. Nunca se inventa um número.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Access<T> {
    Available(T),
    Denied,
    Unavailable { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UptimeInfo {
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeInfo {
    pub mount: String,
    pub label: Option<String>,
    pub file_system: Option<String>,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub is_system: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: Access<u32>,
    pub image_name: String,
    pub path: Access<String>,
    pub working_set_bytes: Access<u64>,
    pub threads: Access<u32>,
    /// Tempo de CPU acumulado (núcleo + usuário), em unidades de 100 ns.
    pub cpu_time_100ns: Access<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
    /// Link simbólico, junction ou outro ponto de reanálise: nunca é seguido.
    pub is_link: bool,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupSource {
    RunKeyUser,
    RunKeyMachine,
    StartupFolderUser,
    StartupFolderAll,
    ScheduledTask,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: StartupSource,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceState {
    Running,
    Stopped,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: String,
    pub state: ServiceState,
    pub start_mode: Access<klyn_core::plan::ServiceStartMode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub size_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GpuUsage {
    /// Maior utilização entre os tipos de motor (3D, vídeo, cópia...) do adaptador mais ocupado,
    /// como o Gerenciador de Tarefas calcula. Em porcentagem, 0..=100.
    pub utilization_percent: Access<f64>,
    /// Memória dedicada em uso somada entre os adaptadores.
    pub dedicated_memory_used_bytes: Access<u64>,
    /// Origem do dado, mostrada ao usuário.
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuHardware {
    pub name: String,
    pub physical_cores: Option<u32>,
    pub logical_processors: Option<u32>,
    pub max_clock_mhz: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuHardware {
    pub name: String,
    pub driver_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryModule {
    pub capacity_bytes: u64,
    pub speed_mhz: Option<u32>,
    pub manufacturer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskHardware {
    pub model: String,
    pub size_bytes: Option<u64>,
    pub media_type: Option<String>,
}

/// Descrição estática do equipamento. Muda raramente, por isso os adaptadores guardam em cache.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HardwareInfo {
    pub cpus: Vec<CpuHardware>,
    pub gpus: Vec<GpuHardware>,
    pub memory_modules: Vec<MemoryModule>,
    pub disks: Vec<DiskHardware>,
    pub board_manufacturer: Option<String>,
    pub board_product: Option<String>,
    pub bios_version: Option<String>,
    pub os_caption: Option<String>,
    pub os_version: Option<String>,
}

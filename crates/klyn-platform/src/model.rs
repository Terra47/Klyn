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

/// Memória em detalhe. Valores que o sistema não informa ficam `Unavailable`/`Denied`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryDetail {
    pub physical_total_bytes: u64,
    /// Livre + standby: o que o sistema entrega a um programa na hora.
    pub available_bytes: u64,
    pub commit_total_bytes: u64,
    pub commit_limit_bytes: u64,
    pub commit_peak_bytes: Option<u64>,
    /// Cache do sistema (arquivos em cache), como o sistema reporta.
    pub system_cache_bytes: u64,
    pub kernel_paged_bytes: u64,
    pub kernel_nonpaged_bytes: u64,
    /// Cache de páginas já usadas, descartável na hora (standby, todas as prioridades).
    pub standby_bytes: Access<u64>,
    /// Páginas alteradas que ainda vão ser gravadas em disco.
    pub modified_bytes: Access<u64>,
    pub free_bytes: Access<u64>,
    /// Memória que o Windows comprime em vez de paginar (processo "Memory Compression").
    pub compressed_bytes: Access<u64>,
    /// Páginas lidas da paginação por segundo (média numa janela curta).
    pub pages_input_per_sec: Access<f64>,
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
    /// Memória privada (commit do processo), a que não é compartilhada com outros.
    pub private_bytes: Access<u64>,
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
    /// Última modificação, em milissegundos desde 1970 (UTC), quando o sistema informa.
    pub modified_ms: Option<u64>,
    /// Identidade do arquivo (volume + índice) quando ele tem mais de um nome (hardlink);
    /// `None` para arquivos comuns. Serve para contar o espaço de um hardlink uma só vez.
    pub hardlink_id: Option<u128>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupSource {
    RunKeyUser,
    RunKeyMachine,
    StartupFolderUser,
    StartupFolderAll,
    ScheduledTask,
    /// Linux: arquivo `.desktop` em `~/.config/autostart`.
    XdgAutostartUser,
    /// Linux: arquivo `.desktop` em `/etc/xdg/autostart` (desligado por ajuste do usuário).
    XdgAutostartAll,
    /// Linux: serviço do systemd do usuário.
    SystemdUser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub source: StartupSource,
    pub enabled: bool,
    /// Empresa informada nos metadados do executável. Não é verificação de assinatura:
    /// o próprio arquivo declara esse nome.
    pub publisher: Option<String>,
    /// Resultado da verificação da assinatura digital do executável (WinVerifyTrust).
    pub signature: SignatureStatus,
}

/// Situação da assinatura digital de um arquivo. `Unknown` quando não foi possível verificar
/// (arquivo ausente, comando sem executável); nunca é apresentado como assinado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignatureStatus {
    /// Assinatura válida e cadeia confiável pelo Windows.
    Valid,
    /// O arquivo não tem assinatura.
    Unsigned,
    /// Tem assinatura, mas ela é inválida, adulterada, expirada ou não confiável.
    Invalid,
    Unknown,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppKind {
    /// Instalador tradicional (chaves Uninstall do registro).
    Win32,
    /// Pacote MSIX/AppX da Microsoft Store.
    Msix,
    /// Linux: pacote da distribuição (dpkg, rpm, pacman).
    Package,
    /// Linux: aplicativo Flatpak.
    Flatpak,
    /// Linux: aplicativo Snap.
    Snap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApp {
    /// Identificador estável no inventário: `win32:<raiz>|<chave>` ou `msix:<nome completo>`.
    pub id: String,
    pub kind: AppKind,
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub size_bytes: Option<u64>,
    /// Data de instalação que o instalador ou o pacote informa (ms desde 1970, 00:00 UTC).
    /// Não é data de último uso: o Windows não guarda isso de forma confiável.
    pub installed_ms: Option<u64>,
}

/// Converte uma data do calendário (UTC, 00:00) em milissegundos desde 1970. `None` se a data
/// for impossível ou anterior a 1970.
pub fn unix_ms_from_ymd(year: i64, month: i64, day: i64) -> Option<u64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year < 1970 {
        return None;
    }
    const DAYS: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let limit = if month == 2 && leap {
        29
    } else {
        DAYS[(month - 1) as usize]
    };
    if day > limit {
        return None;
    }
    // Algoritmo de dias desde a época para o calendário gregoriano (Howard Hinnant).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days).ok().map(|d| d * 86_400_000)
}

#[cfg(test)]
mod date_tests {
    use super::unix_ms_from_ymd;

    #[test]
    fn converts_known_dates() {
        assert_eq!(unix_ms_from_ymd(1970, 1, 1), Some(0));
        assert_eq!(unix_ms_from_ymd(2000, 3, 1), Some(951_868_800_000));
        assert_eq!(unix_ms_from_ymd(2024, 2, 29), Some(1_709_164_800_000));
    }

    #[test]
    fn rejects_impossible_dates() {
        assert_eq!(unix_ms_from_ymd(2023, 2, 29), None);
        assert_eq!(unix_ms_from_ymd(2024, 13, 1), None);
        assert_eq!(unix_ms_from_ymd(1969, 12, 31), None);
        assert_eq!(unix_ms_from_ymd(2024, 4, 31), None);
    }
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
    /// Velocidade nominal do pente (a do rótulo/perfil).
    pub speed_mhz: Option<u32>,
    /// Velocidade em que o pente está rodando agora; abaixo da nominal pode indicar XMP/DOCP desligado.
    pub configured_mhz: Option<u32>,
    /// Onde o pente está (ex.: `DIMM_A1`), como a placa informa.
    pub locator: Option<String>,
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
    /// Total de slots de memória da placa, quando a BIOS informa.
    pub memory_slots: Option<u32>,
    pub disks: Vec<DiskHardware>,
    pub board_manufacturer: Option<String>,
    pub board_product: Option<String>,
    pub bios_version: Option<String>,
    pub os_caption: Option<String>,
    pub os_version: Option<String>,
}

/// Saúde de um disco físico como o Windows informa (MSFT_PhysicalDisk e contadores de
/// confiabilidade). Campo que o sistema não informa fica `None`; nunca é preenchido com zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskHealthInfo {
    pub name: String,
    /// Nome do dispositivo no sistema (`nvme0n1`, `sda`), quando há; só o Linux informa.
    pub device: Option<String>,
    pub media_type: Option<String>,
    pub bus_type: Option<String>,
    pub size_bytes: Option<u64>,
    /// `Healthy`, `Warning`, `Unhealthy` ou `Unknown`, como o Windows classifica.
    pub health: DiskHealthState,
    pub temperature_c: Option<u32>,
    /// Desgaste acumulado, 0 a 100 (100 = fim da vida), quando o disco informa.
    pub wear_percent: Option<u32>,
    pub power_on_hours: Option<u64>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
    /// O disco prevê falha (SMART "PredictFailure"), quando o Windows deixa ler.
    pub predict_failure: Option<bool>,
    /// Tabela SMART completa (discos ATA/SATA), quando o Windows deixa ler.
    pub smart: Vec<klyn_core::smart::SmartAttr>,
    /// Por que não há tabela SMART: `needsAdmin`, `notAta`, `unreadable` ou `noTool`.
    pub smart_note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiskHealthState {
    Healthy,
    Warning,
    Unhealthy,
    Unknown,
}

/// Um evento crítico ou de erro lido do Log de Eventos do Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventRecord {
    /// `System` ou `Application`.
    pub log: String,
    pub provider: String,
    pub event_id: u32,
    /// `true` para nível 1 (crítico); `false` para nível 2 (erro).
    pub critical: bool,
    /// Data e hora UTC como o Windows registra.
    pub time: String,
}

/// Bateria como o Windows informa. Campo ausente fica `None`, nunca zero inventado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub charge_percent: Option<u32>,
    pub charging: Option<bool>,
    /// Capacidade projetada de fábrica, em mWh.
    pub design_mwh: Option<u64>,
    /// Capacidade atual com carga completa, em mWh.
    pub full_charge_mwh: Option<u64>,
    pub cycle_count: Option<u32>,
}

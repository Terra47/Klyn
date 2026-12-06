//! Portas (traits) que o núcleo usa para falar com o sistema operacional.
//! Cada SO fornece um adaptador (`klyn-platform-windows`, `klyn-platform-linux`).

pub mod model;

use klyn_core::plan::{ApprovedPlan, PlanResult};
use klyn_core::Metric;
use model::{
    DirEntry, GpuUsage, HardwareInfo, InstalledApp, MemoryDetail, MemoryInfo, ProcessInfo,
    ServiceInfo, StartupItem, UptimeInfo, VolumeInfo,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("recurso não suportado nesta plataforma: {0}")]
    Unsupported(&'static str),
    #[error("falha ao ler o sistema: {0}")]
    Os(String),
    #[error("acesso negado pelo sistema")]
    AccessDenied,
    #[error("o usuário recusou a elevação")]
    ElevationDeclined,
    #[error("o auxiliar elevado falhou: {0}")]
    Helper(String),
}

pub type Result<T> = std::result::Result<T, PlatformError>;

/// Leituras de métricas do sistema. Retorna `Metric` com valor medido ou indisponível,
/// nunca um valor estimado sem rótulo.
pub trait SystemMetrics: Send + Sync {
    /// Uso de CPU agregado, médio sobre a janela desde a última chamada.
    fn cpu_usage(&self) -> Result<Metric>;
    /// Memória física: total e em uso, como o sistema reporta.
    fn memory(&self) -> Result<MemoryInfo>;
    /// Tempo desde a inicialização do sistema.
    fn uptime(&self) -> Result<UptimeInfo>;
    /// Volumes montados com espaço total e livre.
    fn volumes(&self) -> Result<Vec<VolumeInfo>>;
}

/// Uso de GPU (contadores do sistema). Indisponível é `Access::Unavailable`, nunca zero.
pub trait GpuSource: Send + Sync {
    fn gpu_usage(&self) -> Result<GpuUsage>;
}

/// Memória em detalhe: standby, comprimida, commit, limite de commit e paginação.
pub trait MemoryDetailSource: Send + Sync {
    fn memory_detail(&self) -> Result<MemoryDetail>;
}

/// Descrição do equipamento (CPU, GPU, memória, discos, placa-mãe, BIOS, sistema).
pub trait HardwareSource: Send + Sync {
    fn hardware(&self) -> Result<HardwareInfo>;
}

/// Lista de processos. Campos que o SO nega são marcados explicitamente
/// (`Access::Denied`), nunca preenchidos com zero.
pub trait ProcessSource: Send + Sync {
    fn processes(&self) -> Result<Vec<ProcessInfo>>;
}

/// Leitura (somente leitura) de diretórios, para medir e listar candidatos à limpeza.
/// Nunca segue links simbólicos/junctions: eles aparecem como entradas `is_link`.
pub trait FileSystemScanner: Send + Sync {
    fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>>;
}

/// O que o adaptador guardou na quarentena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moved {
    pub is_dir: bool,
    /// Soma dos tamanhos dos arquivos movidos, como o sistema informa.
    pub bytes: u64,
}

/// Movimentação de itens para a quarentena do Klyn e de volta. Nunca segue links: um link no
/// próprio alvo é recusado; links dentro de uma pasta movem-se como entradas, sem entrar neles.
pub trait QuarantineFs: Send + Sync {
    /// Move `source` para `stored` (cria as pastas de `stored`; recusa se já existe).
    /// Falha, sem alterar nada, se o destino está em outro volume.
    fn move_in(&self, source: &str, stored: &str) -> Result<Moved>;
    /// Devolve `stored` ao lugar de origem. Recusa se `original` já existe (nunca sobrescreve).
    fn move_out(&self, stored: &str, original: &str) -> Result<()>;
    /// Apaga de vez um item guardado (fim do prazo).
    fn remove_stored(&self, stored: &str) -> Result<()>;
}

/// Itens de inicialização (pasta Startup, chaves Run, tarefas de logon).
pub trait StartupRegistry: Send + Sync {
    fn startup_items(&self) -> Result<Vec<StartupItem>>;
}

/// Serviços do sistema (leitura).
pub trait ServiceControl: Send + Sync {
    fn services(&self) -> Result<Vec<ServiceInfo>>;
}

/// Aplicativos instalados (leitura).
pub trait AppInventory: Send + Sync {
    fn installed_apps(&self) -> Result<Vec<InstalledApp>>;
}

/// Execução de um plano aprovado com privilégios elevados (UAC por operação).
/// O executor deve revalidar cada item antes de agir.
pub trait Elevation: Send + Sync {
    /// `strongly_confirmed`: itens que o usuário confirmou de forma reforçada; o auxiliar
    /// revalida e recusa o plano se faltar alguma confirmação.
    fn execute(&self, plan: &ApprovedPlan, strongly_confirmed: &[u32]) -> Result<PlanResult>;
}

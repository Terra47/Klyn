//! Tipos trocados com a interface. Ficam aqui, e não em `klyn-core`, para manter o núcleo
//! independente de Tauri e de geração de tipos.

use klyn_core::memory::{Assessment, Level, Reason};
use klyn_core::plan::{FailureKind, ItemStatus};
use klyn_core::policy::Verdict;
use klyn_core::{Availability, Metric, Unit};
use klyn_platform::model::{Access, GpuUsage, MemoryDetail, MemoryInfo, ProcessInfo, VolumeInfo};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CpuSample {
    /// `None` quando a métrica está indisponível; o motivo vai em `unavailable_reason`.
    pub value: Option<f64>,
    pub unavailable_reason: Option<String>,
    /// Unidade exibida, por exemplo "%".
    pub unit: String,
    /// Janela de amostragem real, em milissegundos.
    pub window_ms: u32,
    /// API do sistema que originou o dado.
    pub source: String,
}

fn unit_label(unit: Unit) -> &'static str {
    match unit {
        Unit::Percent => "%",
        Unit::Bytes => "B",
        Unit::Celsius => "°C",
        Unit::Seconds => "s",
    }
}

impl CpuSample {
    /// Leitura que falhou por inteiro: aparece como indisponível, com o motivo, sem derrubar a tela.
    pub fn failed(reason: impl Into<String>) -> Self {
        Self {
            value: None,
            unavailable_reason: Some(reason.into()),
            unit: "%".into(),
            window_ms: 0,
            source: "-".into(),
        }
    }
}

impl From<Metric> for CpuSample {
    fn from(m: Metric) -> Self {
        let (value, unavailable_reason) = match m.value {
            Availability::Measured(v) => (Some(v), None),
            Availability::Unavailable { reason } => (None, Some(reason)),
        };
        Self {
            value,
            unavailable_reason,
            unit: unit_label(m.unit).to_owned(),
            window_ms: m.window.millis(),
            source: m.source.0,
        }
    }
}

/// Um valor numérico que pode estar indisponível, sempre com o motivo quando falta.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub value: Option<f64>,
    pub unavailable_reason: Option<String>,
}

impl Reading {
    pub fn available(value: f64) -> Self {
        Self {
            value: Some(value),
            unavailable_reason: None,
        }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            value: None,
            unavailable_reason: Some(reason.into()),
        }
    }

    pub fn from_access(a: Access<f64>) -> Self {
        match a {
            Access::Available(v) => Self::available(v),
            Access::Denied => Self::unavailable("acesso negado pelo sistema"),
            Access::Unavailable { reason } => Self::unavailable(reason),
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDto {
    /// Porcentagem em uso (0 a 100), calculada a partir de usado/total.
    pub used_percent: Reading,
    pub used_bytes: Option<f64>,
    pub total_bytes: Option<f64>,
    pub source: Option<String>,
}

impl MemoryDto {
    pub fn from_info(m: MemoryInfo) -> Self {
        let total = m.total_bytes as f64;
        let percent = if m.total_bytes == 0 {
            Reading::unavailable("o sistema informou memória total zero")
        } else {
            Reading::available((m.used_bytes as f64 / total * 100.0).clamp(0.0, 100.0))
        };
        Self {
            used_percent: percent,
            used_bytes: Some(m.used_bytes as f64),
            total_bytes: Some(total),
            source: Some(m.source),
        }
    }

    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            used_percent: Reading::unavailable(reason),
            used_bytes: None,
            total_bytes: None,
            source: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VolumeDto {
    pub mount: String,
    pub label: Option<String>,
    pub total_bytes: f64,
    pub free_bytes: f64,
    pub used_percent: f64,
    pub is_system: bool,
}

impl From<VolumeInfo> for VolumeDto {
    fn from(v: VolumeInfo) -> Self {
        let used = v.total_bytes.saturating_sub(v.free_bytes);
        let used_percent = if v.total_bytes == 0 {
            0.0
        } else {
            used as f64 / v.total_bytes as f64 * 100.0
        };
        Self {
            mount: v.mount,
            label: v.label,
            total_bytes: v.total_bytes as f64,
            free_bytes: v.free_bytes as f64,
            used_percent,
            is_system: v.is_system,
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GpuDto {
    pub utilization: Reading,
    pub source: String,
}

impl From<GpuUsage> for GpuDto {
    fn from(g: GpuUsage) -> Self {
        Self {
            utilization: Reading::from_access(g.utilization_percent),
            source: g.source,
        }
    }
}

/// Um processo da lista. Campos que o sistema negou ficam `None`, com o motivo em `denied`.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProcessDto {
    pub pid: u32,
    pub name: String,
    pub path: Option<String>,
    /// Memória residente (working set) em bytes.
    pub working_set_bytes: Option<f64>,
    /// Memória privada (a que não é compartilhada) em bytes.
    pub private_bytes: Option<f64>,
    /// Taxa de crescimento da memória privada, em bytes por minuto, quando a regra de indício
    /// de vazamento foi atingida (`klyn-core::memory_trend`).
    pub growth_bytes_per_minute: Option<f64>,
    /// Quantos minutos de leituras sustentam esse indício.
    pub growth_observed_minutes: Option<f64>,
    /// Minutos de leitura já coletados para o indício de vazamento (quando ainda não há indício).
    pub growth_collecting_minutes: Option<f64>,
    /// Variação da memória privada nesse período, em bytes (pode ser negativa).
    pub growth_delta_bytes: Option<f64>,
    pub threads: Option<u32>,
    /// Tempo de CPU acumulado, em unidades de 100 ns (a interface não o mostra; o percentual vem do Rust).
    #[serde(skip)]
    #[specta(skip)]
    pub cpu_time_100ns: Option<u64>,
    /// Uso de CPU desde a leitura anterior (100 % = todos os núcleos). `None` até haver duas leituras.
    pub cpu_percent: Option<f64>,
    /// Há quantos segundos o processo está acima do limite de CPU (diagnóstico), se estiver.
    pub high_cpu_seconds: Option<u32>,
    /// Verdadeiro se o sistema negou o acesso a algum dado deste processo.
    pub partly_denied: bool,
    /// Processo essencial do sistema: a interface não oferece encerrá-lo e o núcleo recusa mesmo assim.
    pub protected: bool,
    /// O Klyn congelou este processo (suspendeu as threads) e ainda não o retomou.
    pub frozen: bool,
    /// O Klyn pôs este processo em Modo de Eficiência (prioridade baixa + EcoQoS).
    pub efficiency: bool,
}

fn available<T>(a: Access<T>) -> (Option<T>, bool) {
    match a {
        Access::Available(v) => (Some(v), false),
        Access::Denied => (None, true),
        Access::Unavailable { .. } => (None, false),
    }
}

impl From<ProcessInfo> for ProcessDto {
    fn from(p: ProcessInfo) -> Self {
        let (path, d1) = available(p.path);
        let (ws, d2) = available(p.working_set_bytes);
        let (threads, d3) = available(p.threads);
        let (private, d5) = available(p.private_bytes);
        let (cpu_time, d4) = available(p.cpu_time_100ns);
        Self {
            pid: p.pid,
            name: p.image_name,
            path,
            working_set_bytes: ws.map(|b| b as f64),
            private_bytes: private.map(|b| b as f64),
            growth_bytes_per_minute: None,
            growth_observed_minutes: None,
            growth_collecting_minutes: None,
            growth_delta_bytes: None,
            threads,
            cpu_time_100ns: cpu_time,
            cpu_percent: None,
            high_cpu_seconds: None,
            partly_denied: d1 || d2 || d3 || d4 || d5,
            protected: true,
            frozen: false,
            efficiency: false,
        }
    }
}

/// O que a política diz sobre encerrar um processo, antes de qualquer ação.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EndReviewDto {
    pub pid: u32,
    pub name: String,
    /// `allow`, `confirm` (confirmação reforçada) ou `deny`.
    pub verdict: String,
    /// Código estável do motivo (ex.: `CriticalProcess`), traduzido pela interface.
    pub reason: Option<String>,
}

impl EndReviewDto {
    pub fn new(pid: u32, name: String, verdict: Verdict) -> Self {
        let (verdict, reason) = match verdict {
            Verdict::Allow => ("allow", None),
            Verdict::RequireStrongConfirmation(r) => ("confirm", Some(format!("{r:?}"))),
            Verdict::Deny(r) => ("deny", Some(format!("{r:?}"))),
        };
        Self {
            pid,
            name,
            verdict: verdict.to_owned(),
            reason,
        }
    }
}

/// Resultado de uma tentativa de encerrar um processo.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EndOutcomeDto {
    /// `succeeded`, `skipped` ou `failed`.
    pub status: String,
    /// Tipo da falha (`AccessDenied`, `NotFound`, `TargetChanged`...), quando falhou.
    pub failure: Option<String>,
    pub detail: Option<String>,
    /// Se o resultado foi gravado no diário de operações.
    pub journaled: bool,
}

impl EndOutcomeDto {
    pub fn new(status: &ItemStatus, journaled: bool) -> Self {
        match status {
            ItemStatus::Succeeded => Self {
                status: "succeeded".into(),
                failure: None,
                detail: None,
                journaled,
            },
            ItemStatus::Skipped => Self {
                status: "skipped".into(),
                failure: None,
                detail: None,
                journaled,
            },
            ItemStatus::Failed { kind, detail } => Self {
                status: "failed".into(),
                failure: Some(failure_code(*kind).to_owned()),
                detail: detail.clone(),
                journaled,
            },
        }
    }
}

fn failure_code(kind: FailureKind) -> &'static str {
    match kind {
        FailureKind::AccessDenied => "AccessDenied",
        FailureKind::NotFound => "NotFound",
        FailureKind::InUse => "InUse",
        FailureKind::PolicyDenied => "PolicyDenied",
        FailureKind::TargetChanged => "TargetChanged",
        FailureKind::Other => "Other",
    }
}

/// Um achado do Painel, sempre com a regra que o gerou (valor, limite e duração).
#[derive(Debug, Clone, Serialize, Type, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FindingDto {
    /// `cpu_high`, `memory_high` ou `disk_full`.
    pub kind: String,
    /// Disco afetado, quando o achado é de um volume.
    pub subject: Option<String>,
    pub value: f64,
    pub threshold: f64,
    /// Há quantos segundos o valor está acima do limite (só para regras sustentadas).
    pub sustained_seconds: Option<u32>,
    /// Módulo onde o usuário investiga: `performance`, `memory` ou `storage`.
    pub module: String,
}

fn bytes_reading(a: Access<u64>) -> Reading {
    Reading::from_access(match a {
        Access::Available(v) => Access::Available(v as f64),
        Access::Denied => Access::Denied,
        Access::Unavailable { reason } => Access::Unavailable { reason },
    })
}

/// Um motivo da avaliação de pressão. `code`: `commit_high`, `low_available` ou `heavy_paging`.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PressureReasonDto {
    pub code: String,
    pub value: f64,
    pub threshold: f64,
}

/// Memória em detalhe e a avaliação de pressão, com as regras e limites à vista.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDetailDto {
    pub physical_total_bytes: f64,
    pub available_bytes: f64,
    pub commit_total_bytes: f64,
    pub commit_limit_bytes: f64,
    pub commit_peak_bytes: Option<f64>,
    pub system_cache_bytes: f64,
    pub kernel_paged_bytes: f64,
    pub kernel_nonpaged_bytes: f64,
    pub standby_bytes: Reading,
    pub modified_bytes: Reading,
    pub free_bytes: Reading,
    pub compressed_bytes: Reading,
    pub pages_input_per_sec: Reading,
    /// `healthy`, `watch` ou `pressure`.
    pub level: String,
    pub reasons: Vec<PressureReasonDto>,
    pub commit_percent: Option<f64>,
    pub available_percent: Option<f64>,
    pub source: String,
    /// Maior taxa de paginação (páginas lidas do disco por segundo) vista desde que o Klyn abriu,
    /// só enquanto a tela Memória estava aberta.
    pub pages_input_peak: Option<f64>,
}

impl MemoryDetailDto {
    pub fn new(d: MemoryDetail, a: Assessment) -> Self {
        use klyn_core::memory::{
            COMMIT_HIGH_PERCENT, HEAVY_PAGING_PAGES_PER_SEC, LOW_AVAILABLE_PERCENT,
        };
        let reasons = a
            .reasons
            .iter()
            .map(|r| match *r {
                Reason::CommitHigh(v) => ("commit_high", v, COMMIT_HIGH_PERCENT),
                Reason::LowAvailable(v) => ("low_available", v, LOW_AVAILABLE_PERCENT),
                Reason::HeavyPaging(v) => ("heavy_paging", v, HEAVY_PAGING_PAGES_PER_SEC),
            })
            .map(|(code, value, threshold)| PressureReasonDto {
                code: code.to_owned(),
                value,
                threshold,
            })
            .collect();
        Self {
            physical_total_bytes: d.physical_total_bytes as f64,
            available_bytes: d.available_bytes as f64,
            commit_total_bytes: d.commit_total_bytes as f64,
            commit_limit_bytes: d.commit_limit_bytes as f64,
            commit_peak_bytes: d.commit_peak_bytes.map(|v| v as f64),
            system_cache_bytes: d.system_cache_bytes as f64,
            kernel_paged_bytes: d.kernel_paged_bytes as f64,
            kernel_nonpaged_bytes: d.kernel_nonpaged_bytes as f64,
            standby_bytes: bytes_reading(d.standby_bytes),
            modified_bytes: bytes_reading(d.modified_bytes),
            free_bytes: bytes_reading(d.free_bytes),
            compressed_bytes: bytes_reading(d.compressed_bytes),
            pages_input_per_sec: Reading::from_access(d.pages_input_per_sec),
            level: match a.level {
                Level::Healthy => "healthy",
                Level::Watch => "watch",
                Level::Pressure => "pressure",
            }
            .to_owned(),
            reasons,
            commit_percent: a.commit_percent,
            available_percent: a.available_percent,
            source: d.source,
            pages_input_peak: None,
        }
    }
}

/// Uma linha da atividade recente (vem do diário; nunca editada).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDto {
    /// Milissegundos desde a época Unix.
    pub recorded_at_ms: f64,
    /// Tipo da operação, por exemplo `end_process`.
    pub operation: String,
    pub target: String,
    /// `succeeded`, `skipped` ou `failed`.
    pub status: String,
    pub failure: Option<String>,
}

impl From<klyn_store::JournalEntry> for ActivityDto {
    fn from(e: klyn_store::JournalEntry) -> Self {
        Self {
            recorded_at_ms: e.recorded_at_ms as f64,
            operation: e.operation_kind,
            target: e.target,
            status: e.status,
            failure: e.failure_kind,
        }
    }
}

/// Tudo o que o Painel mostra, num único pacote por amostra.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Milissegundos desde a época Unix (cabe em f64 sem perda).
    pub timestamp_ms: f64,
    pub cpu: CpuSample,
    pub memory: MemoryDto,
    pub gpu: Option<GpuDto>,
    pub uptime_seconds: Reading,
    pub volumes: Vec<VolumeDto>,
    pub volumes_unavailable_reason: Option<String>,
    pub findings: Vec<FindingDto>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::{MetricKind, SampleWindow};

    fn w() -> SampleWindow {
        SampleWindow::from_millis(1000).expect("janela válida")
    }

    #[test]
    fn measured_metric_keeps_value_and_unit() {
        let m = Metric::percent(MetricKind::CpuUsage, 42.0, w(), "PDH").expect("válida");
        let s = CpuSample::from(m);
        assert_eq!(s.value, Some(42.0));
        assert_eq!(s.unit, "%");
        assert_eq!(s.window_ms, 1000);
        assert!(s.unavailable_reason.is_none());
    }

    #[test]
    fn failed_cpu_reading_is_unavailable_with_reason_not_an_error() {
        let s = CpuSample::failed("PdhGetFormattedCounterValue falhou (0x800007D6)");
        assert_eq!(s.value, None);
        assert!(s.unavailable_reason.unwrap().contains("0x800007D6"));
    }

    #[test]
    fn unavailable_metric_has_reason_and_no_value() {
        let m = Metric::unavailable(MetricKind::CpuUsage, Unit::Percent, w(), "PDH", "sem dado");
        let s = CpuSample::from(m);
        assert_eq!(s.value, None);
        assert_eq!(s.unavailable_reason.as_deref(), Some("sem dado"));
    }

    #[test]
    fn memory_percent_is_computed_not_invented() {
        let m = MemoryDto::from_info(MemoryInfo {
            total_bytes: 200,
            used_bytes: 50,
            source: "teste".into(),
        });
        assert_eq!(m.used_percent.value, Some(25.0));
        let zero = MemoryDto::from_info(MemoryInfo {
            total_bytes: 0,
            used_bytes: 0,
            source: "teste".into(),
        });
        assert_eq!(zero.used_percent.value, None);
        assert!(zero.used_percent.unavailable_reason.is_some());
    }

    #[test]
    fn denied_gpu_reading_says_why() {
        let r = Reading::from_access(Access::Denied);
        assert_eq!(r.value, None);
        assert!(r.unavailable_reason.is_some());
    }

    #[test]
    fn volume_percent_handles_zero_total() {
        let v = VolumeDto::from(VolumeInfo {
            mount: "C:".into(),
            label: None,
            file_system: None,
            total_bytes: 0,
            free_bytes: 0,
            is_system: true,
        });
        assert_eq!(v.used_percent, 0.0);
    }

    #[test]
    fn denied_process_fields_are_marked_not_zeroed() {
        let p = ProcessDto::from(ProcessInfo {
            pid: 4,
            parent_pid: Access::Denied,
            image_name: "System".into(),
            path: Access::Denied,
            working_set_bytes: Access::Available(1024),
            private_bytes: Access::Denied,
            threads: Access::Unavailable { reason: "x".into() },
            cpu_time_100ns: Access::Denied,
        });
        assert!(p.partly_denied);
        assert_eq!(p.path, None);
        assert_eq!(p.working_set_bytes, Some(1024.0));
        assert_eq!(p.threads, None);
    }

    #[test]
    fn verdicts_map_to_stable_codes() {
        use klyn_core::policy::DenyReason;
        let deny = EndReviewDto::new(4, "System".into(), Verdict::Deny(DenyReason::OwnProcess));
        assert_eq!(deny.verdict, "deny");
        assert_eq!(deny.reason.as_deref(), Some("OwnProcess"));
        let ok = EndReviewDto::new(9, "a.exe".into(), Verdict::Allow);
        assert_eq!((ok.verdict.as_str(), ok.reason), ("allow", None));
    }

    #[test]
    fn failed_outcome_keeps_kind_and_detail() {
        let o = EndOutcomeDto::new(
            &ItemStatus::Failed {
                kind: FailureKind::AccessDenied,
                detail: Some("x".into()),
            },
            true,
        );
        assert_eq!(o.status, "failed");
        assert_eq!(o.failure.as_deref(), Some("AccessDenied"));
        assert!(o.journaled);
    }
}

/// Um nó da árvore de espaço ocupado (pasta ou arquivo).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UsageNodeDto {
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: f64,
    pub files: f64,
    pub children: Vec<UsageNodeDto>,
    /// Bytes de filhos menores que não aparecem em `children`.
    pub others_bytes: f64,
    /// Verdadeiro se parte desta pasta não pôde ser lida ou foi pulada (links).
    pub partial: bool,
}

impl From<klyn_services::storage::UsageNode> for UsageNodeDto {
    fn from(n: klyn_services::storage::UsageNode) -> Self {
        Self {
            name: n.name,
            is_dir: n.is_dir,
            size_bytes: n.size_bytes as f64,
            files: n.files as f64,
            children: n.children.into_iter().map(Self::from).collect(),
            others_bytes: n.others_bytes as f64,
            partial: n.partial,
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UsageReportDto {
    pub root: UsageNodeDto,
    pub cancelled: bool,
    pub skipped_links: f64,
    pub unreadable_dirs: f64,
}

/// Estado da análise de espaço: em andamento (com progresso) ou concluída (com o relatório).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StorageStatusDto {
    pub running: bool,
    pub root: Option<String>,
    pub files_seen: f64,
    pub bytes_seen: f64,
    pub report: Option<UsageReportDto>,
}

/// Quanto uma categoria de limpeza documentada ocupa agora (medição somente leitura).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupCategoryDto {
    pub id: String,
    pub path: Option<String>,
    pub bytes: f64,
    pub files: f64,
    pub needs_elevation: bool,
    pub partial: bool,
}

impl From<klyn_services::cleanup_scan::CategoryUsage> for CleanupCategoryDto {
    fn from(c: klyn_services::cleanup_scan::CategoryUsage) -> Self {
        Self {
            id: c.id.to_owned(),
            path: c.path,
            bytes: c.bytes as f64,
            files: c.files as f64,
            needs_elevation: c.needs_elevation,
            partial: c.partial,
        }
    }
}

/// Um item candidato à limpeza, para pré-visualização (nada é apagado ao listar).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupCandidateDto {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub bytes: f64,
    pub files: f64,
    pub partial: bool,
}

impl From<klyn_services::cleanup_scan::Candidate> for CleanupCandidateDto {
    fn from(c: klyn_services::cleanup_scan::Candidate) -> Self {
        Self {
            path: c.path,
            name: c.name,
            is_dir: c.is_dir,
            bytes: c.bytes as f64,
            files: c.files as f64,
            partial: c.partial,
        }
    }
}

/// Veredito da política para um item selecionado, antes de qualquer ação.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReviewItemDto {
    pub path: String,
    pub allowed: bool,
    /// Código do motivo quando não permitido (a interface traduz).
    pub reason: Option<String>,
}

/// Resultado de um item da limpeza.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupItemResultDto {
    pub path: String,
    /// `quarantined`, `skipped` ou `failed`.
    pub status: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanupRunDto {
    pub items: Vec<CleanupItemResultDto>,
    /// Falso se o diário não pôde registrar (a ação já aconteceu; a interface avisa).
    pub journaled: bool,
}

/// Item guardado na quarentena.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct QuarantineItemDto {
    pub id: f64,
    pub category: String,
    pub original_path: String,
    pub is_dir: bool,
    pub size_bytes: f64,
    pub created_at_ms: f64,
    /// Quando o prazo termina e o item é apagado de vez.
    pub expires_at_ms: f64,
}

/// Pasta de dados que talvez seja resíduo de um aplicativo desinstalado. É uma suposição.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ResidueDto {
    pub path: String,
    pub name: String,
    pub bytes: f64,
    pub age_days: Option<f64>,
    /// `low` ou `medium`.
    pub confidence: String,
}

impl From<klyn_services::residue_scan::Residue> for ResidueDto {
    fn from(r: klyn_services::residue_scan::Residue) -> Self {
        Self {
            path: r.path,
            name: r.name,
            bytes: r.bytes as f64,
            age_days: r.age_days.map(|d| d as f64),
            confidence: match r.confidence {
                klyn_core::residue::Confidence::Low => "low",
                klyn_core::residue::Confidence::Medium => "medium",
            }
            .to_owned(),
        }
    }
}

/// Descrição do equipamento como o Windows informa (WMI). Só leitura.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HardwareDto {
    pub cpus: Vec<CpuHardwareDto>,
    pub gpus: Vec<GpuHardwareDto>,
    pub memory_modules: Vec<MemoryModuleDto>,
    pub memory_slots: Option<u32>,
    pub disks: Vec<DiskHardwareDto>,
    pub board_manufacturer: Option<String>,
    pub board_product: Option<String>,
    pub bios_version: Option<String>,
    pub os_caption: Option<String>,
    pub os_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CpuHardwareDto {
    pub name: String,
    pub physical_cores: Option<u32>,
    pub logical_processors: Option<u32>,
    pub max_clock_mhz: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GpuHardwareDto {
    pub name: String,
    pub driver_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryModuleDto {
    pub capacity_bytes: f64,
    pub speed_mhz: Option<u32>,
    pub configured_mhz: Option<u32>,
    pub locator: Option<String>,
    pub manufacturer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskHardwareDto {
    pub model: String,
    pub size_bytes: Option<f64>,
    pub media_type: Option<String>,
}

impl From<klyn_platform::model::HardwareInfo> for HardwareDto {
    fn from(h: klyn_platform::model::HardwareInfo) -> Self {
        Self {
            cpus: h
                .cpus
                .into_iter()
                .map(|c| CpuHardwareDto {
                    name: c.name,
                    physical_cores: c.physical_cores,
                    logical_processors: c.logical_processors,
                    max_clock_mhz: c.max_clock_mhz,
                })
                .collect(),
            gpus: h
                .gpus
                .into_iter()
                .map(|g| GpuHardwareDto {
                    name: g.name,
                    driver_version: g.driver_version,
                })
                .collect(),
            memory_modules: h
                .memory_modules
                .into_iter()
                .map(|m| MemoryModuleDto {
                    capacity_bytes: m.capacity_bytes as f64,
                    speed_mhz: m.speed_mhz,
                    configured_mhz: m.configured_mhz,
                    locator: m.locator,
                    manufacturer: m.manufacturer,
                })
                .collect(),
            memory_slots: h.memory_slots,
            disks: h
                .disks
                .into_iter()
                .map(|d| DiskHardwareDto {
                    model: d.model,
                    size_bytes: d.size_bytes.map(|b| b as f64),
                    media_type: d.media_type,
                })
                .collect(),
            board_manufacturer: h.board_manufacturer,
            board_product: h.board_product,
            bios_version: h.bios_version,
            os_caption: h.os_caption,
            os_version: h.os_version,
        }
    }
}

/// Saúde de um disco como o Windows informa, com os avisos calculados pelo núcleo.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskHealthDto {
    pub name: String,
    /// Nome do dispositivo no sistema (`nvme0n1`, `sda`); só no Linux.
    pub device: Option<String>,
    pub media_type: Option<String>,
    pub bus_type: Option<String>,
    pub size_bytes: Option<f64>,
    /// `Healthy`, `Warning`, `Unhealthy` ou `Unknown`.
    pub health: String,
    pub temperature_c: Option<u32>,
    pub wear_percent: Option<u32>,
    pub power_on_hours: Option<f64>,
    pub read_errors: Option<f64>,
    pub write_errors: Option<f64>,
    /// Códigos de aviso (`HighWear`, `IoErrors`...), traduzidos pela interface.
    pub notes: Vec<String>,
    /// `good`, `caution`, `bad` ou `unknown` (Bom, Atenção, Ruim, sem dados).
    pub verdict: String,
    /// Por que o veredito não é "Bom" (códigos como `reallocated`, `wearHigh`).
    pub reasons: Vec<String>,
    /// O disco prevê falha (SMART), quando o Windows deixa ler.
    pub predict_failure: Option<bool>,
    pub reallocated_sectors: Option<f64>,
    pub pending_sectors: Option<f64>,
    pub uncorrectable_sectors: Option<f64>,
    /// Tabela SMART completa (discos ATA/SATA), quando o Windows deixa ler.
    pub smart: Vec<SmartAttrDto>,
    /// Por que não há SMART: `needsAdmin`, `notAta`, `unreadable` ou `noTool`.
    pub smart_note: Option<String>,
}

/// Um atributo SMART. Os valores vêm do disco, sem nenhuma conversão.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SmartAttrDto {
    pub id: u32,
    pub current: u32,
    pub worst: u32,
    /// Limite do fabricante; 0 = sem limite informado.
    pub threshold: u32,
    pub raw: f64,
    /// O valor atual chegou ao limite: o disco diz que está no fim.
    pub failing: bool,
}

impl From<klyn_platform::model::DiskHealthInfo> for DiskHealthDto {
    fn from(d: klyn_platform::model::DiskHealthInfo) -> Self {
        use klyn_core::disk::{assess, Health, Reading};
        use klyn_platform::model::DiskHealthState as S;
        let state = match d.health {
            S::Healthy => Health::Healthy,
            S::Warning => Health::Warning,
            S::Unhealthy => Health::Unhealthy,
            S::Unknown => Health::Unknown,
        };
        let notes = assess(
            state,
            &Reading {
                wear_percent: d.wear_percent,
                temperature_c: d.temperature_c,
                read_errors: d.read_errors,
                write_errors: d.write_errors,
            },
        )
        .into_iter()
        .map(|n| format!("{n:?}"))
        .collect();
        use klyn_core::smart::{self, Facts};
        // O SMART completa o que os contadores do Windows não trazem (temperatura, horas).
        let temperature_c = d.temperature_c.or_else(|| {
            smart::raw_of(&d.smart, smart::ID_TEMPERATURE)
                .map(|r| (r & 0xFF) as u32)
                .filter(|t| *t > 0 && *t < 125)
        });
        let power_on_hours = d
            .power_on_hours
            .or_else(|| smart::raw_of(&d.smart, smart::ID_POWER_ON_HOURS));
        let (verdict, reasons) = smart::verdict(&Facts {
            windows_status: match d.health {
                S::Healthy => Some(0),
                S::Warning => Some(1),
                S::Unhealthy => Some(2),
                S::Unknown => None,
            },
            predict_failure: d.predict_failure,
            is_hdd: d.media_type.as_deref() == Some("HDD"),
            wear_percent: d.wear_percent,
            temperature_c,
            read_errors: d.read_errors,
            write_errors: d.write_errors,
            attrs: d.smart.clone(),
        });
        Self {
            verdict: match verdict {
                smart::Verdict::Good => "good",
                smart::Verdict::Caution => "caution",
                smart::Verdict::Bad => "bad",
                smart::Verdict::Unknown => "unknown",
            }
            .to_owned(),
            reasons: reasons.into_iter().map(|r| r.code().to_owned()).collect(),
            predict_failure: d.predict_failure,
            reallocated_sectors: smart::raw_of(&d.smart, smart::ID_REALLOCATED).map(|v| v as f64),
            pending_sectors: smart::raw_of(&d.smart, smart::ID_PENDING).map(|v| v as f64),
            uncorrectable_sectors: smart::raw_of(&d.smart, smart::ID_UNCORRECTABLE)
                .map(|v| v as f64),
            smart_note: d.smart_note.clone(),
            smart: d
                .smart
                .iter()
                .map(|a| SmartAttrDto {
                    id: u32::from(a.id),
                    current: u32::from(a.current),
                    worst: u32::from(a.worst),
                    threshold: u32::from(a.threshold),
                    raw: a.raw as f64,
                    failing: a.failing(),
                })
                .collect(),
            name: d.name,
            device: d.device,
            media_type: d.media_type,
            bus_type: d.bus_type,
            size_bytes: d.size_bytes.map(|b| b as f64),
            health: format!("{:?}", d.health),
            temperature_c,
            wear_percent: d.wear_percent,
            power_on_hours: power_on_hours.map(|h| h as f64),
            read_errors: d.read_errors.map(|e| e as f64),
            write_errors: d.write_errors.map(|e| e as f64),
            notes,
        }
    }
}

/// Bateria como o Windows informa, com o desgaste calculado pelo núcleo.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BatteryDto {
    pub charge_percent: Option<u32>,
    pub charging: Option<bool>,
    pub design_mwh: Option<f64>,
    pub full_charge_mwh: Option<f64>,
    pub cycle_count: Option<u32>,
    pub wear_percent: Option<u32>,
    pub notes: Vec<String>,
}

impl From<klyn_platform::model::BatteryInfo> for BatteryDto {
    fn from(b: klyn_platform::model::BatteryInfo) -> Self {
        let wear = klyn_core::battery::wear_percent(b.design_mwh, b.full_charge_mwh);
        Self {
            charge_percent: b.charge_percent,
            charging: b.charging,
            design_mwh: b.design_mwh.map(|v| v as f64),
            full_charge_mwh: b.full_charge_mwh.map(|v| v as f64),
            cycle_count: b.cycle_count,
            wear_percent: wear,
            notes: klyn_core::battery::assess(wear)
                .into_iter()
                .map(|n| format!("{n:?}"))
                .collect(),
        }
    }
}

/// Eventos repetidos do Log de Eventos, agrupados por origem e número.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EventGroupDto {
    pub log: String,
    pub provider: String,
    pub event_id: u32,
    pub critical: bool,
    pub count: u32,
    pub last_time: String,
    /// Código da dica (`UnexpectedShutdown`...), traduzido pela interface; vazio se desconhecido.
    pub hint: Option<String>,
}

impl EventGroupDto {
    pub fn from_records(records: Vec<klyn_platform::model::EventRecord>) -> Vec<Self> {
        use klyn_core::events::{group, Level, Record};
        let recs: Vec<Record> = records
            .into_iter()
            .map(|r| Record {
                log: r.log,
                provider: r.provider,
                event_id: r.event_id,
                level: if r.critical {
                    Level::Critical
                } else {
                    Level::Error
                },
                time: r.time,
            })
            .collect();
        group(&recs)
            .into_iter()
            .map(|g| Self {
                log: g.log,
                provider: g.provider,
                event_id: g.event_id,
                critical: g.level == Level::Critical,
                count: g.count,
                last_time: g.last_time,
                hint: g.hint.map(str::to_string),
            })
            .collect()
    }
}

/// Um item que inicia com o Windows (só leitura).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StartupItemDto {
    pub id: String,
    pub name: String,
    pub command: String,
    /// `run_user`, `run_machine`, `folder_user`, `folder_all` ou `task`.
    pub source: String,
    pub enabled: bool,
    /// O Klyn consegue ativar/desativar este item sem administrador.
    pub can_toggle: bool,
    /// Alterar este item pede administrador (UAC).
    pub needs_admin: bool,
    /// Empresa declarada pelo próprio executável (não é verificação de assinatura).
    pub publisher: Option<String>,
    /// `valid`, `unsigned`, `invalid` ou `unknown` (WinVerifyTrust; `unknown` = não verificado).
    pub signature: String,
    /// Medição do que o programa consome agora, só quando ele está em execução.
    pub impact: Option<StartupImpactDto>,
}

/// O que os processos em execução deste programa consomem agora (medido, não previsto).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StartupImpactDto {
    pub processes: u32,
    pub working_set_bytes: f64,
    pub cpu_time_ms: f64,
}

impl From<klyn_services::startup_impact::StartupImpact> for StartupImpactDto {
    fn from(i: klyn_services::startup_impact::StartupImpact) -> Self {
        Self {
            processes: i.processes,
            working_set_bytes: i.working_set_bytes as f64,
            cpu_time_ms: i.cpu_time_ms as f64,
        }
    }
}

impl From<klyn_platform::model::StartupItem> for StartupItemDto {
    fn from(i: klyn_platform::model::StartupItem) -> Self {
        use klyn_platform::model::StartupSource as S;
        let source = match i.source {
            S::RunKeyUser => "run_user",
            S::RunKeyMachine => "run_machine",
            S::StartupFolderUser => "folder_user",
            S::StartupFolderAll => "folder_all",
            S::ScheduledTask => "task",
            S::XdgAutostartUser => "xdg_user",
            S::XdgAutostartAll => "xdg_all",
            S::SystemdUser => "systemd_user",
        };
        let can_toggle = klyn_services::startup::supported(i.source)
            && !i.id.to_ascii_lowercase().starts_with("task:\\microsoft\\");
        Self {
            id: i.id,
            name: i.name,
            command: i.command,
            can_toggle,
            needs_admin: klyn_services::startup::needs_admin(i.source),
            source: source.to_owned(),
            enabled: i.enabled,
            publisher: i.publisher,
            signature: match i.signature {
                klyn_platform::model::SignatureStatus::Valid => "valid",
                klyn_platform::model::SignatureStatus::Unsigned => "unsigned",
                klyn_platform::model::SignatureStatus::Invalid => "invalid",
                klyn_platform::model::SignatureStatus::Unknown => "unknown",
            }
            .to_owned(),
            impact: None,
        }
    }
}

/// Um aplicativo instalado (só leitura). O tamanho é a estimativa que o próprio instalador informa.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAppDto {
    /// Identificador no inventário, usado para pedir a desinstalação.
    pub id: String,
    pub name: String,
    /// `win32` ou `msix`.
    pub kind: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub estimated_size_bytes: Option<f64>,
    /// Data de instalação informada pelo instalador (ms desde 1970). Não é data de último uso.
    pub installed_ms: Option<f64>,
}

impl From<klyn_platform::model::InstalledApp> for InstalledAppDto {
    fn from(a: klyn_platform::model::InstalledApp) -> Self {
        Self {
            id: a.id,
            name: a.name,
            kind: match a.kind {
                klyn_platform::model::AppKind::Win32 => "win32",
                klyn_platform::model::AppKind::Msix => "msix",
                klyn_platform::model::AppKind::Package => "package",
                klyn_platform::model::AppKind::Flatpak => "flatpak",
                klyn_platform::model::AppKind::Snap => "snap",
            }
            .to_owned(),
            version: a.version,
            publisher: a.publisher,
            install_location: a.install_location,
            estimated_size_bytes: a.size_bytes.map(|b| b as f64),
            installed_ms: a.installed_ms.map(|m| m as f64),
        }
    }
}

/// O que a política diz sobre desinstalar um app, antes de qualquer ação.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UninstallReviewDto {
    pub app_id: String,
    pub name: String,
    /// `allow`, `confirm` (confirmação reforçada) ou `deny`.
    pub verdict: String,
    /// Código estável do motivo (ex.: `ProtectedApp`), traduzido pela interface.
    pub reason: Option<String>,
}

impl UninstallReviewDto {
    pub fn new(app_id: String, name: String, verdict: Verdict) -> Self {
        let (verdict, reason) = match verdict {
            Verdict::Allow => ("allow", None),
            Verdict::RequireStrongConfirmation(r) => ("confirm", Some(format!("{r:?}"))),
            Verdict::Deny(r) => ("deny", Some(format!("{r:?}"))),
        };
        Self {
            app_id,
            name,
            verdict: verdict.to_owned(),
            reason,
        }
    }
}

/// Um serviço do sistema com o que o Klyn pode fazer com ele.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ServiceDto {
    pub name: String,
    pub display_name: String,
    /// `running`, `stopped` ou `other`.
    pub state: String,
    /// `automatic`, `manual`, `disabled`, ou `None` se o sistema não informou.
    pub start_mode: Option<String>,
    /// O que a política diz de DESATIVAR: `allow`, `confirm` ou `deny`.
    pub verdict: String,
    pub reason: Option<String>,
    /// Estado que o serviço tinha antes de o Klyn mexer, se o Klyn já mexeu.
    pub saved_mode: Option<String>,
}

pub fn mode_code(m: klyn_core::plan::ServiceStartMode) -> &'static str {
    match m {
        klyn_core::plan::ServiceStartMode::Automatic => "automatic",
        klyn_core::plan::ServiceStartMode::Manual => "manual",
        klyn_core::plan::ServiceStartMode::Disabled => "disabled",
    }
}

pub fn parse_mode(code: &str) -> Option<klyn_core::plan::ServiceStartMode> {
    match code {
        "automatic" => Some(klyn_core::plan::ServiceStartMode::Automatic),
        "manual" => Some(klyn_core::plan::ServiceStartMode::Manual),
        "disabled" => Some(klyn_core::plan::ServiceStartMode::Disabled),
        _ => None,
    }
}

impl ServiceDto {
    pub fn new(
        s: klyn_platform::model::ServiceInfo,
        verdict: klyn_core::policy::Verdict,
        saved_mode: Option<String>,
    ) -> Self {
        use klyn_core::policy::Verdict;
        let (verdict, reason) = match verdict {
            Verdict::Allow => ("allow", None),
            Verdict::RequireStrongConfirmation(r) => ("confirm", Some(format!("{r:?}"))),
            Verdict::Deny(r) => ("deny", Some(format!("{r:?}"))),
        };
        Self {
            name: s.name,
            display_name: s.display_name,
            state: match s.state {
                klyn_platform::model::ServiceState::Running => "running",
                klyn_platform::model::ServiceState::Stopped => "stopped",
                klyn_platform::model::ServiceState::Other => "other",
            }
            .to_owned(),
            start_mode: match s.start_mode {
                klyn_platform::model::Access::Available(m) => Some(mode_code(m).to_owned()),
                _ => None,
            },
            verdict: verdict.to_owned(),
            reason,
            saved_mode,
        }
    }
}

/// Um programa que o Klyn sugere encerrar para liberar memória. É só uma sugestão: nada acontece sem o usuário marcar e confirmar.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ReliefCandidateDto {
    pub pid: u32,
    pub name: String,
    pub path: String,
    /// Memória privada do processo, em bytes (o que ele deve liberar ao fechar).
    pub private_bytes: f64,
    /// `xbox`, `widgets`, `phoneLink`, `skype` ou `edge`.
    pub reason: String,
}

/// O que aconteceu com um programa da lista de Liberar memória.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ReliefItemDto {
    pub pid: u32,
    pub name: String,
    /// `succeeded` (conferido: o processo não existe mais), `reopened` (encerrado, mas o programa
    /// abriu de novo sozinho), `skipped` ou `failed`.
    pub status: String,
    /// Tipo da falha (`AccessDenied`, `TargetChanged`, `StillRunning`...), quando falhou.
    pub failure: Option<String>,
    /// Explicação do Windows para a falha, quando há.
    pub detail: Option<String>,
}

/// Resultado de Liberar memória: o que foi encerrado e a memória realmente liberada, medida.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ReliefResultDto {
    pub items: Vec<ReliefItemDto>,
    /// Memória disponível depois menos antes, em bytes (medida). `None` se não foi possível medir.
    pub freed_bytes: Option<f64>,
}

/// Uma temperatura medida, com a origem dela.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TempReadingDto {
    pub celsius: f64,
    /// `nvml`, `hwinfo`, `libreHardwareMonitor`, `openHardwareMonitor` ou `acpi`.
    pub source: String,
    /// Nome do sensor como a fonte informa.
    pub label: String,
    /// Verdadeiro quando não é a temperatura do próprio chip (zona térmica do ACPI).
    pub approximate: bool,
    /// `normal`, `warm` (80 °C ou mais) ou `hot` (90 °C ou mais).
    pub level: String,
}

/// O que cada fonte respondeu, para explicar ao usuário a falta de leitura.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TempSourceDto {
    pub source: String,
    /// `read`, `notAvailable` ou `failed`.
    pub status: String,
    /// Quantos sensores (em `read`) ou o motivo (em `failed`).
    pub detail: Option<String>,
}

/// Temperaturas de CPU e GPU. Sem leitura, o campo fica vazio: nunca há número inventado.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TemperatureDto {
    pub cpu: Option<TempReadingDto>,
    pub gpu: Option<TempReadingDto>,
    pub sources: Vec<TempSourceDto>,
}

impl TemperatureDto {
    pub fn new(t: klyn_core::temperature::Temperatures) -> Self {
        use klyn_core::temperature::{level, AttemptStatus, Level, TempReading};
        let reading = |r: TempReading| TempReadingDto {
            celsius: r.celsius,
            source: r.source.code().to_owned(),
            label: r.label,
            approximate: r.approximate,
            level: match level(r.celsius) {
                Level::Normal => "normal",
                Level::Warm => "warm",
                Level::Hot => "hot",
            }
            .to_owned(),
        };
        Self {
            cpu: t.cpu.map(reading),
            gpu: t.gpu.map(reading),
            sources: t
                .attempts
                .into_iter()
                .map(|a| {
                    let (status, detail) = match a.status {
                        AttemptStatus::Read(n) => ("read", Some(n.to_string())),
                        AttemptStatus::NotAvailable => ("notAvailable", None),
                        AttemptStatus::Failed(e) => ("failed", Some(e)),
                    };
                    TempSourceDto {
                        source: a.source.code().to_owned(),
                        status: status.to_owned(),
                        detail,
                    }
                })
                .collect(),
        }
    }
}

/// Pedido de pesquisa de arquivos.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchQueryDto {
    /// Pastas onde procurar (caminhos absolutos).
    pub roots: Vec<String>,
    pub name: Option<String>,
    /// Códigos de tipo (`image`, `video`...); vazio = qualquer.
    pub kinds: Vec<String>,
    pub min_size_bytes: f64,
    /// Só arquivos sem modificação há mais de tantos dias.
    pub older_than_days: Option<f64>,
}

/// Um arquivo encontrado. `blocked` diz por que o Klyn não o apaga (`protected` ou `personal`).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FileHitDto {
    pub path: String,
    pub size_bytes: f64,
    pub modified_ms: Option<f64>,
    pub kind: String,
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultDto {
    pub hits: Vec<FileHitDto>,
    pub truncated: bool,
    pub matched: f64,
    pub unreadable_dirs: f64,
    pub cancelled: bool,
}

/// Andamento da pesquisa e, quando termina, o resultado.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SearchStatusDto {
    pub running: bool,
    pub files_seen: f64,
    pub result: Option<SearchResultDto>,
}

/// Por que o Klyn não apaga este caminho (`None` = pode, depois da pré-visualização).
pub fn blocked_reason(policy: &klyn_core::policy::Policy, path: &str) -> Option<String> {
    match policy.check_path(path) {
        Verdict::Allow => None,
        Verdict::RequireStrongConfirmation(_) => Some("personal".to_owned()),
        Verdict::Deny(_) => Some("protected".to_owned()),
    }
}

/// Pedido de varredura: `quick`, `complete`, `disk` (com `target` = ponto de montagem) ou
/// `custom` (com `target` = pasta).
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanRequestDto {
    pub mode: String,
    pub target: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanFolderDto {
    pub path: String,
    pub bytes: f64,
    pub files: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanKindDto {
    pub kind: String,
    pub files: f64,
    pub bytes: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanCopyDto {
    pub path: String,
    pub modified_ms: Option<f64>,
    pub blocked: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanDuplicateDto {
    pub size_bytes: f64,
    pub wasted_bytes: f64,
    pub copies: Vec<ScanCopyDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanReportDto {
    pub mode: String,
    pub roots: Vec<String>,
    pub files: f64,
    pub bytes: f64,
    pub by_kind: Vec<ScanKindDto>,
    pub big_files: Vec<FileHitDto>,
    pub big_folders: Vec<ScanFolderDto>,
    /// Pastas logo abaixo da raiz varrida, com o tamanho total de cada uma.
    pub top_folders: Vec<ScanFolderDto>,
    pub old_files: Vec<FileHitDto>,
    pub duplicates: Vec<ScanDuplicateDto>,
    pub unreadable_dirs: f64,
    pub skipped_links: f64,
    pub cancelled: bool,
    pub duplicates_checked: bool,
    /// Pastas que mais cresceram desde a varredura anterior do mesmo alvo.
    pub growth: Vec<ScanGrowthDto>,
    pub growth_since_ms: Option<f64>,
    /// Quando a varredura terminou (ms desde 1970). Vazio em relatórios salvos por versões antigas.
    #[serde(default)]
    pub finished_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanGrowthDto {
    pub path: String,
    pub bytes: f64,
    pub previous_bytes: f64,
}

/// Andamento da varredura: fase (`walking`, `hashing`, `done`), contagens e, no fim, o relatório.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanStatusDto {
    pub running: bool,
    pub paused: bool,
    pub phase: String,
    pub files_seen: f64,
    pub bytes_seen: f64,
    pub groups_total: f64,
    pub groups_done: f64,
    pub elapsed_ms: f64,
    pub report: Option<ScanReportDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GrowthPointDto {
    pub at_ms: f64,
    pub used_bytes: f64,
}

/// Uso de um disco ao longo do tempo (medições reais guardadas pelo Klyn) e a projeção, quando
/// há dados suficientes para ela.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskGrowthDto {
    pub mount: String,
    pub points: Vec<GrowthPointDto>,
    pub total_bytes: Option<f64>,
    pub bytes_per_day: Option<f64>,
    pub days_until_full: Option<f64>,
}

/// Resultado da última limpeza automática.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoCleanLastDto {
    pub at_ms: f64,
    pub moved: f64,
    pub failed: f64,
    pub skipped_recent: f64,
    pub bytes: f64,
    pub error: Option<String>,
}

impl From<klyn_core::autoclean::LastRun> for AutoCleanLastDto {
    fn from(r: klyn_core::autoclean::LastRun) -> Self {
        Self {
            at_ms: r.at_ms as f64,
            moved: f64::from(r.moved),
            failed: f64::from(r.failed),
            skipped_recent: f64::from(r.skipped_recent),
            bytes: r.bytes as f64,
            error: r.error,
        }
    }
}

/// Configuração da limpeza automática e o estado real da tarefa no Agendador.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoCleanDto {
    pub enabled: bool,
    /// `daily`, `weekly` ou `monthly`.
    pub every: String,
    pub hour: f64,
    pub min_age_days: f64,
    pub categories: Vec<String>,
    pub allowed_categories: Vec<String>,
    pub age_choices: Vec<f64>,
    /// Modo Personalizado: cada ação com a própria idade.
    pub custom: bool,
    pub ages: Vec<AutoCleanAgeDto>,
    /// A tarefa existe de fato no Agendador de Tarefas (pode divergir se alguém a apagou lá).
    pub task_installed: bool,
    /// Este sistema sabe agendar (hoje, só Windows).
    pub supported: bool,
    pub last: Option<AutoCleanLastDto>,
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoCleanInputDto {
    pub enabled: bool,
    pub every: String,
    pub hour: f64,
    pub min_age_days: f64,
    pub categories: Vec<String>,
    pub custom: bool,
    pub ages: Vec<AutoCleanAgeDto>,
}

/// Idade mínima (dias) de uma ação de limpeza, no modo Personalizado.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoCleanAgeDto {
    pub category: String,
    pub days: f64,
}

/// O que a limpeza automática moveria agora, por categoria (sem mover nada).
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AutoCleanPreviewDto {
    pub category: String,
    pub count: f64,
    pub bytes: f64,
    pub skipped_recent: f64,
    /// Alguns exemplos de caminho (no máximo 10).
    pub sample: Vec<String>,
}

/// Resultado de apagar de vez itens da quarentena.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PurgeResultDto {
    pub purged: f64,
    pub bytes: f64,
    pub failures: Vec<String>,
}

/// Configuração do Modo Foco.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FocusConfigDto {
    pub auto: bool,
    pub power_plan: bool,
    pub focus_apps: Vec<String>,
    pub secondary_apps: Vec<String>,
}

/// Sessão do Modo Foco em andamento.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FocusActiveDto {
    pub started_ms: f64,
    /// Ligada sozinha (app em foco ou tela cheia) e não pela pessoa.
    pub auto: bool,
    pub process_count: u32,
    /// Nomes distintos dos programas rebaixados.
    pub programs: Vec<String>,
    pub power_plan_switched: bool,
    /// O que o passo de memória fez: `notNeeded`, `done` ou `failed`.
    pub memory_step: String,
    pub trimmed: u32,
    /// `none`, `purged` ou o motivo da recusa (ex.: exige administrador).
    pub standby: String,
    /// Memória disponível depois menos antes do passo de memória (medida).
    pub freed_bytes: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FocusDto {
    pub supported: bool,
    pub config: FocusConfigDto,
    pub active: Option<FocusActiveDto>,
    /// Resumo da última sessão desta execução do Klyn.
    pub last: Option<FocusSummaryDto>,
}

/// Resumo mostrado ao desligar o Modo Foco.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FocusSummaryDto {
    /// Quando o Modo Foco foi desligado (ms desde 1970).
    pub ended_ms: f64,
    /// Foi desligado sozinho (já não havia app em foco nem tela cheia) e não pela pessoa.
    pub auto: bool,
    pub adjusted: u32,
    pub restored: u32,
    /// Processos que já tinham fechado ou que o Windows não deixou restaurar.
    pub not_restored: u32,
    pub duration_seconds: f64,
    pub power_plan_restored: bool,
    pub trimmed: u32,
    pub standby: String,
    pub freed_bytes: Option<f64>,
}

/// Resultado de um arquivo na mudança para outro disco ou pasta.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MoveItemDto {
    pub path: String,
    /// `moved`, `copiedOriginalKept` ou `failed`.
    pub status: String,
    pub bytes: f64,
    pub dest: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MoveFilesDto {
    pub items: Vec<MoveItemDto>,
}

#[cfg(test)]
mod scan_report_file_tests {
    use super::*;

    fn sample() -> ScanReportDto {
        ScanReportDto {
            mode: "complete".into(),
            roots: vec!["C:\\".into()],
            files: 3.0,
            bytes: 300.0,
            by_kind: vec![ScanKindDto {
                kind: "video".into(),
                files: 1.0,
                bytes: 200.0,
            }],
            big_files: vec![FileHitDto {
                path: "C:\\a.mkv".into(),
                size_bytes: 200.0,
                modified_ms: Some(1.0),
                kind: "video".into(),
                blocked: None,
            }],
            big_folders: vec![],
            top_folders: vec![],
            old_files: vec![],
            duplicates: vec![],
            unreadable_dirs: 0.0,
            skipped_links: 0.0,
            cancelled: false,
            duplicates_checked: true,
            growth: vec![],
            growth_since_ms: None,
            finished_ms: Some(1_700_000_000_000.0),
        }
    }

    #[test]
    fn saved_report_round_trips_through_json() {
        let json = serde_json::to_vec(&sample()).unwrap();
        let back: ScanReportDto = serde_json::from_slice(&json).unwrap();
        assert_eq!(back.finished_ms, Some(1_700_000_000_000.0));
        assert_eq!(back.big_files[0].path, "C:\\a.mkv");
        assert_eq!(back.by_kind[0].bytes, 200.0);
    }

    #[test]
    fn report_without_finished_time_still_loads() {
        let mut v: serde_json::Value = serde_json::to_value(sample()).unwrap();
        v.as_object_mut().unwrap().remove("finishedMs");
        v.as_object_mut().unwrap().remove("growthSinceMs");
        let back: ScanReportDto = serde_json::from_value(v).unwrap();
        assert_eq!(back.finished_ms, None);
    }

    #[test]
    fn garbage_file_does_not_load() {
        assert!(serde_json::from_slice::<ScanReportDto>(b"{ nao e json").is_err());
    }
}

/// Resumo de uma métrica numa sessão de jogo.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionStatDto {
    pub avg: f64,
    pub max: f64,
    pub p95: f64,
    pub samples: u32,
}

impl From<klyn_core::game_session::Stat> for SessionStatDto {
    fn from(s: klyn_core::game_session::Stat) -> Self {
        Self {
            avg: s.avg,
            max: s.max,
            p95: s.p95,
            samples: s.samples,
        }
    }
}

/// Relatório de uma sessão de jogo. Métrica ausente = o sistema não deu a leitura.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GameSessionDto {
    pub id: f64,
    pub started_ms: f64,
    pub ended_ms: f64,
    pub duration_seconds: f64,
    pub name: Option<String>,
    pub cpu: Option<SessionStatDto>,
    pub ram: Option<SessionStatDto>,
    pub gpu: Option<SessionStatDto>,
    pub cpu_temp: Option<SessionStatDto>,
    pub gpu_temp: Option<SessionStatDto>,
    /// Medido pelo Klyn via ETW, ou pelo RTSS como alternativa; sem nenhum dos dois, ausente.
    pub fps: Option<SessionStatDto>,
    /// `thermal`, `gpu`, `cpu`, `memory`, `none` ou `unknown`.
    pub bottleneck: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GameSessionsDto {
    /// O recurso só existe no Windows por enquanto.
    pub supported: bool,
    pub enabled: bool,
    /// Há uma sessão em andamento agora.
    pub running: bool,
    /// O RTSS está aberto (alternativa de FPS, caso a medição própria do Klyn não possa ligar).
    pub rtss_detected: bool,
    pub sessions: Vec<GameSessionDto>,
}

/// Opções do overlay próprio.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayConfigDto {
    pub enabled: bool,
    /// `topRight`, `topLeft`, `bottomRight` ou `bottomLeft`.
    pub corner: String,
    /// Medidas mostradas: `cpu`, `gpu`, `ram`, `cpuTemp`, `gpuTemp`.
    pub metrics: Vec<String>,
    /// `detailed` ou `compact`.
    pub layout: String,
    /// `small`, `medium` ou `large`.
    pub text_size: String,
    /// Opacidade do fundo, em porcentagem.
    pub opacity: u32,
    /// Margem até a borda da tela, em pixels lógicos.
    pub margin: u32,
    /// Intervalo entre leituras, em milissegundos.
    pub interval_ms: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OverlayDto {
    /// O overlay só existe no Windows por enquanto.
    pub supported: bool,
    pub config: OverlayConfigDto,
}

/// Opções dos alertas em segundo plano (temperatura e saúde dos discos).
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BgAlertConfigDto {
    pub enabled: bool,
    /// Limite de temperatura da CPU, em °C (75, 80, 85, 90 ou 95).
    pub cpu_temp_limit: u32,
    pub gpu_temp_limit: u32,
    pub disk_health: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BgAlertsDto {
    /// Só existe no Windows por enquanto.
    pub supported: bool,
    pub config: BgAlertConfigDto,
}

/// Aviso enviado à interface, que o traduz e mostra como notificação do sistema.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BgAlertEventDto {
    pub kind: String,
    pub subject: Option<String>,
    pub value: Option<f64>,
    pub limit: Option<f64>,
}

//! Tipos trocados com a interface. Ficam aqui, e não em `klyn-core`, para manter o núcleo
//! independente de Tauri e de geração de tipos.

use klyn_core::{Availability, Metric, Unit};
use klyn_platform::model::{Access, GpuUsage, MemoryInfo, ProcessInfo, VolumeInfo};
use serde::Serialize;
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
    pub threads: Option<u32>,
    /// Verdadeiro se o sistema negou o acesso a algum dado deste processo.
    pub partly_denied: bool,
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
        Self {
            pid: p.pid,
            name: p.image_name,
            path,
            working_set_bytes: ws.map(|b| b as f64),
            threads,
            partly_denied: d1 || d2 || d3,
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
            threads: Access::Unavailable { reason: "x".into() },
        });
        assert!(p.partly_denied);
        assert_eq!(p.path, None);
        assert_eq!(p.working_set_bytes, Some(1024.0));
        assert_eq!(p.threads, None);
    }
}

//! Tipos trocados com a interface. Ficam aqui, e não em `klyn-core`, para manter o núcleo
//! independente de Tauri e de geração de tipos.

use klyn_core::{Availability, Metric, Unit};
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
}

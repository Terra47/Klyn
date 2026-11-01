use crate::{CoreError, Result};
use serde::{Deserialize, Serialize};

/// Unidade de uma métrica. Toda métrica exibida carrega a sua unidade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    Percent,
    Bytes,
    Celsius,
    Seconds,
}

/// O que está sendo medido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetricKind {
    CpuUsage,
    MemoryUsed,
}

/// Janela de amostragem: durante quantos milissegundos o valor foi calculado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleWindow {
    millis: u32,
}

impl SampleWindow {
    pub fn from_millis(millis: u32) -> Result<Self> {
        if millis == 0 {
            return Err(CoreError::EmptyWindow);
        }
        Ok(Self { millis })
    }

    pub fn millis(self) -> u32 {
        self.millis
    }
}

/// Origem do dado (API do sistema), exibida ao usuário.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source(pub String);

/// Uma métrica pode estar medida ou indisponível. Nunca se inventa um valor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Availability {
    Measured(f64),
    Unavailable { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Metric {
    pub kind: MetricKind,
    pub unit: Unit,
    pub window: SampleWindow,
    pub source: Source,
    pub value: Availability,
}

impl Metric {
    /// Constrói uma métrica de porcentagem, rejeitando valores fora de 0..=100.
    pub fn percent(
        kind: MetricKind,
        value: f64,
        window: SampleWindow,
        source: impl Into<String>,
    ) -> Result<Self> {
        if !value.is_finite() || !(0.0..=100.0).contains(&value) {
            return Err(CoreError::OutOfRange(format!(
                "{value} não é uma porcentagem"
            )));
        }
        Ok(Self {
            kind,
            unit: Unit::Percent,
            window,
            source: Source(source.into()),
            value: Availability::Measured(value),
        })
    }

    pub fn unavailable(
        kind: MetricKind,
        unit: Unit,
        window: SampleWindow,
        source: impl Into<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            unit,
            window,
            source: Source(source.into()),
            value: Availability::Unavailable {
                reason: reason.into(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w() -> SampleWindow {
        SampleWindow::from_millis(1000).expect("janela válida")
    }

    #[test]
    fn rejects_empty_window() {
        assert_eq!(SampleWindow::from_millis(0), Err(CoreError::EmptyWindow));
    }

    #[test]
    fn percent_accepts_bounds() {
        assert!(Metric::percent(MetricKind::CpuUsage, 0.0, w(), "t").is_ok());
        assert!(Metric::percent(MetricKind::CpuUsage, 100.0, w(), "t").is_ok());
    }

    #[test]
    fn percent_rejects_invalid() {
        for v in [-0.1, 100.1, f64::NAN, f64::INFINITY] {
            assert!(
                Metric::percent(MetricKind::CpuUsage, v, w(), "t").is_err(),
                "{v}"
            );
        }
    }

    #[test]
    fn unavailable_carries_reason_not_a_value() {
        let m = Metric::unavailable(MetricKind::CpuUsage, Unit::Celsius, w(), "t", "sem sensor");
        assert!(matches!(m.value, Availability::Unavailable { .. }));
    }
}

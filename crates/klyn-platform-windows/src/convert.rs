use klyn_core::{Metric, MetricKind, SampleWindow, Unit};

/// Descrição da fonte exibida ao usuário.
pub const CPU_SOURCE: &str = "PDH: \\Processor Information(_Total)\\% Processor Utility";

/// Converte a leitura bruta do contador em uma métrica de CPU.
///
/// - `None` significa que ainda não há amostra válida: a métrica sai como indisponível, com motivo.
/// - O contador `% Processor Utility` pode passar de 100 com frequência turbo; o Gerenciador de
///   Tarefas limita a 100, e o Klyn faz o mesmo. Valores negativos ou não finitos são tratados como
///   indisponíveis, nunca corrigidos para um número plausível.
pub fn cpu_metric(raw: Option<f64>, window: SampleWindow) -> Metric {
    match raw {
        Some(v) if v.is_finite() && v >= 0.0 => {
            match Metric::percent(MetricKind::CpuUsage, v.min(100.0), window, CPU_SOURCE) {
                Ok(m) => m,
                Err(_) => unavailable(window, "valor fora do intervalo esperado"),
            }
        }
        Some(_) => unavailable(window, "o contador devolveu um valor inválido"),
        None => unavailable(window, "aguardando a segunda amostra do contador"),
    }
}

fn unavailable(window: SampleWindow, reason: &str) -> Metric {
    Metric::unavailable(
        MetricKind::CpuUsage,
        Unit::Percent,
        window,
        CPU_SOURCE,
        reason,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::Availability;

    fn w() -> SampleWindow {
        SampleWindow::from_millis(1000).expect("janela válida")
    }

    fn value(m: &Metric) -> Option<f64> {
        match m.value {
            Availability::Measured(v) => Some(v),
            Availability::Unavailable { .. } => None,
        }
    }

    #[test]
    fn normal_value_is_kept() {
        assert_eq!(value(&cpu_metric(Some(37.5), w())), Some(37.5));
    }

    #[test]
    fn turbo_value_above_100_is_capped() {
        assert_eq!(value(&cpu_metric(Some(131.0), w())), Some(100.0));
    }

    #[test]
    fn missing_sample_is_unavailable_with_reason() {
        let m = cpu_metric(None, w());
        assert!(matches!(m.value, Availability::Unavailable { .. }));
        assert_eq!(m.unit, Unit::Percent);
    }

    #[test]
    fn invalid_values_are_unavailable_not_corrected() {
        for v in [-1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(value(&cpu_metric(Some(v), w())), None, "{v}");
        }
    }
}

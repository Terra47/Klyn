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

pub fn cpu_unavailable(window: SampleWindow, reason: &str) -> Metric {
    unavailable(window, reason)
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

/// Nome de instância do contador "GPU Engine": `pid_<n>_luid_0x<h>_0x<l>_phys_<n>_eng_<n>_engtype_<tipo>`.
/// Devolve (adaptador, tipo de motor), ou `None` se o formato não for o esperado.
pub fn parse_gpu_engine_instance(name: &str) -> Option<(String, String)> {
    let luid_start = name.find("luid_")? + "luid_".len();
    let eng_pos = name.find("_eng_")?;
    if eng_pos <= luid_start {
        return None;
    }
    let adapter = name[luid_start..eng_pos].to_owned();
    let kind = name[name.find("engtype_")? + "engtype_".len()..].to_owned();
    if adapter.is_empty() || kind.is_empty() {
        return None;
    }
    Some((adapter, kind))
}

/// Como o Gerenciador de Tarefas: soma por (adaptador, tipo de motor) entre processos e fica com o
/// maior total. Instâncias que não conseguimos interpretar são ignoradas, e se NENHUMA for
/// interpretável o resultado é `None` (indisponível), nunca zero.
pub fn gpu_utilization(samples: &[(String, f64)]) -> Option<f64> {
    use std::collections::HashMap;
    let mut sums: HashMap<(String, String), f64> = HashMap::new();
    let mut parsed_any = false;
    for (name, value) in samples {
        if let Some(key) = parse_gpu_engine_instance(name) {
            parsed_any = true;
            if value.is_finite() && *value >= 0.0 {
                *sums.entry(key).or_insert(0.0) += value;
            }
        }
    }
    if !parsed_any {
        return None;
    }
    let max = sums.values().copied().fold(0.0_f64, f64::max);
    Some(max.clamp(0.0, 100.0))
}

#[cfg(test)]
mod gpu_tests {
    use super::*;

    const A: &str = "pid_100_luid_0x00000000_0x0000AB12_phys_0_eng_0_engtype_3D";
    const B: &str = "pid_200_luid_0x00000000_0x0000AB12_phys_0_eng_0_engtype_3D";
    const C: &str = "pid_200_luid_0x00000000_0x0000AB12_phys_0_eng_1_engtype_VideoDecode";

    #[test]
    fn parses_instance_names() {
        assert_eq!(
            parse_gpu_engine_instance(A),
            Some(("0x00000000_0x0000AB12_phys_0".into(), "3D".into()))
        );
        assert_eq!(parse_gpu_engine_instance("lixo"), None);
    }

    #[test]
    fn sums_per_engine_type_and_takes_the_max() {
        let samples = vec![(A.into(), 30.0), (B.into(), 25.0), (C.into(), 40.0)];
        // 3D = 55, VideoDecode = 40 -> 55
        assert_eq!(gpu_utilization(&samples), Some(55.0));
    }

    #[test]
    fn clamps_to_100() {
        let samples = vec![(A.into(), 80.0), (B.into(), 60.0)];
        assert_eq!(gpu_utilization(&samples), Some(100.0));
    }

    #[test]
    fn unparseable_or_empty_is_unavailable_not_zero() {
        assert_eq!(gpu_utilization(&[]), None);
        assert_eq!(gpu_utilization(&[("x".into(), 50.0)]), None);
    }
}

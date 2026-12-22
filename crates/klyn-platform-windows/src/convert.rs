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

/// Número do processo no começo do nome de instância (`pid_<n>_...`).
pub fn gpu_instance_pid(name: &str) -> Option<u32> {
    name.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

/// Uso de GPU por processo: dentro de cada processo soma as instâncias do mesmo (adaptador, tipo de
/// motor) e fica com o maior total, como o Gerenciador de Tarefas. Instância ilegível é ignorada.
pub fn gpu_utilization_by_pid(samples: &[(String, f64)]) -> Vec<(u32, f64)> {
    use std::collections::HashMap;
    let mut sums: HashMap<(u32, String, String), f64> = HashMap::new();
    for (name, value) in samples {
        let (Some(pid), Some((adapter, kind))) =
            (gpu_instance_pid(name), parse_gpu_engine_instance(name))
        else {
            continue;
        };
        if value.is_finite() && *value >= 0.0 {
            *sums.entry((pid, adapter, kind)).or_insert(0.0) += value;
        }
    }
    let mut per_pid: HashMap<u32, f64> = HashMap::new();
    for ((pid, _, _), v) in sums {
        let e = per_pid.entry(pid).or_insert(0.0);
        *e = e.max(v);
    }
    let mut out: Vec<(u32, f64)> = per_pid
        .into_iter()
        .map(|(p, v)| (p, v.clamp(0.0, 100.0)))
        .collect();
    out.sort_by_key(|(p, _)| *p);
    out
}

/// Memória de vídeo dedicada por processo: soma das instâncias de cada PID (uma por adaptador).
pub fn gpu_memory_by_pid(samples: &[(String, f64)]) -> Vec<(u32, u64)> {
    use std::collections::HashMap;
    let mut sums: HashMap<u32, u64> = HashMap::new();
    for (name, value) in samples {
        let Some(pid) = gpu_instance_pid(name) else {
            continue;
        };
        if value.is_finite() && *value >= 0.0 {
            *sums.entry(pid).or_insert(0) += *value as u64;
        }
    }
    let mut out: Vec<(u32, u64)> = sums.into_iter().collect();
    out.sort_by_key(|(p, _)| *p);
    out
}

#[cfg(test)]
mod gpu_process_tests {
    use super::*;

    const A: &str = "pid_100_luid_0x00000000_0x0000AB12_phys_0_eng_0_engtype_3D";
    const A2: &str = "pid_100_luid_0x00000000_0x0000AB12_phys_0_eng_3_engtype_3D";
    const A3: &str = "pid_100_luid_0x00000000_0x0000AB12_phys_0_eng_5_engtype_Copy";
    const B: &str = "pid_200_luid_0x00000000_0x0000AB12_phys_0_eng_0_engtype_3D";

    #[test]
    fn pid_comes_from_the_instance_name() {
        assert_eq!(gpu_instance_pid(A), Some(100));
        assert_eq!(gpu_instance_pid("lixo"), None);
        assert_eq!(gpu_instance_pid("pid_x_luid"), None);
    }

    #[test]
    fn utilization_sums_engines_of_a_type_then_takes_the_busiest_type() {
        let s = vec![
            (A.into(), 30.0),
            (A2.into(), 25.0),
            (A3.into(), 40.0),
            (B.into(), 5.0),
            ("lixo".into(), 99.0),
        ];
        assert_eq!(gpu_utilization_by_pid(&s), vec![(100, 55.0), (200, 5.0)]);
        assert!(gpu_utilization_by_pid(&[]).is_empty());
    }

    #[test]
    fn utilization_is_clamped_and_invalid_values_ignored() {
        let s = vec![(A.into(), 80.0), (A2.into(), 70.0), (B.into(), f64::NAN)];
        assert_eq!(gpu_utilization_by_pid(&s), vec![(100, 100.0)]);
    }

    #[test]
    fn memory_sums_per_pid() {
        let s = vec![
            ("pid_100_luid_0x0_0x1_phys_0".into(), 1000.0),
            ("pid_100_luid_0x0_0x2_phys_0".into(), 500.0),
            ("pid_200_luid_0x0_0x1_phys_0".into(), 64.0),
            ("lixo".into(), 9.0),
        ];
        assert_eq!(gpu_memory_by_pid(&s), vec![(100, 1500), (200, 64)]);
    }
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

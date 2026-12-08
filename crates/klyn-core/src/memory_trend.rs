//! Tendência de crescimento da memória privada de um processo (indício de vazamento).
//!
//! Regra, à vista do usuário: em pelo menos 10 minutos de leituras, a memória privada cresceu
//! pelo menos 50 MiB, de forma estável (ajuste linear com R² >= 0,9) e subindo. Isso é um
//! INDÍCIO, não prova: carregar um arquivo grande também faz a memória subir. Sem leituras
//! suficientes não se afirma nada. Só vê o tempo em que quem alimenta o rastreador está lendo.

use std::collections::{HashMap, VecDeque};

/// Tempo mínimo coberto pelas leituras para qualquer afirmação.
pub const MIN_SPAN_MS: i64 = 10 * 60 * 1000;
/// Crescimento mínimo ajustado ao longo da janela.
pub const MIN_GROWTH_BYTES: f64 = 50.0 * 1024.0 * 1024.0;
/// Quão estável (linear) o crescimento precisa ser.
pub const MIN_R_SQUARED: f64 = 0.9;
/// Menor intervalo entre duas leituras guardadas do mesmo processo.
const MIN_GAP_MS: i64 = 15_000;
/// Janela guardada: 30 minutos.
const WINDOW_MS: i64 = 30 * 60 * 1000;
const MIN_SAMPLES: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Growth {
    /// Taxa ajustada, em bytes por minuto.
    pub bytes_per_minute: f64,
    /// Quanto cresceu ao longo da janela observada (taxa x tempo).
    pub grown_bytes: f64,
    /// Minutos de leituras que sustentam a conclusão.
    pub observed_minutes: f64,
}

/// Andamento da coleta de um processo, antes (ou sem) o indício de vazamento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    /// Minutos já cobertos pelas leituras guardadas.
    pub span_minutes: f64,
    /// Variação da memória privada entre a primeira e a última leitura guardada (pode ser negativa).
    pub delta_bytes: f64,
}

#[derive(Debug, Default)]
pub struct GrowthTracker {
    samples: HashMap<u32, VecDeque<(i64, f64)>>,
}

impl GrowthTracker {
    /// Registra a leitura e devolve o indício de crescimento, se a regra for atingida.
    pub fn observe(&mut self, pid: u32, now_ms: i64, private_bytes: Option<u64>) -> Option<Growth> {
        let Some(bytes) = private_bytes else {
            // leitura ausente: não se afirma nada sobre o intervalo, recomeça
            self.samples.remove(&pid);
            return None;
        };
        let q = self.samples.entry(pid).or_default();
        if let Some(&(t, last)) = q.back() {
            if now_ms <= t {
                return evaluate(q);
            }
            // PID reaproveitado ou queda grande: histórico antigo não vale mais
            if (bytes as f64) < last * 0.5 {
                q.clear();
            } else if now_ms - t < MIN_GAP_MS {
                return evaluate(q);
            }
        }
        q.push_back((now_ms, bytes as f64));
        while q.front().is_some_and(|&(t, _)| now_ms - t > WINDOW_MS) {
            q.pop_front();
        }
        evaluate(q)
    }

    /// Quanto da janela já foi coletada e como a memória variou nela. `None` sem duas leituras.
    pub fn progress(&self, pid: u32) -> Option<Progress> {
        let q = self.samples.get(&pid)?;
        let (first, last) = (q.front()?, q.back()?);
        (last.0 > first.0).then(|| Progress {
            span_minutes: (last.0 - first.0) as f64 / 60_000.0,
            delta_bytes: last.1 - first.1,
        })
    }

    pub fn retain_alive(&mut self, alive: &[u32]) {
        self.samples.retain(|pid, _| alive.contains(pid));
    }
}

fn evaluate(q: &VecDeque<(i64, f64)>) -> Option<Growth> {
    let (first, last) = (q.front()?, q.back()?);
    let span = last.0 - first.0;
    if span < MIN_SPAN_MS || q.len() < MIN_SAMPLES {
        return None;
    }
    let n = q.len() as f64;
    // tempo em minutos desde a primeira leitura, para números bem condicionados
    let xs: Vec<f64> = q
        .iter()
        .map(|&(t, _)| (t - first.0) as f64 / 60_000.0)
        .collect();
    let ys: Vec<f64> = q.iter().map(|&(_, b)| b).collect();
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let syy: f64 = ys.iter().map(|y| (y - my).powi(2)).sum();
    if sxx <= 0.0 || syy <= 0.0 {
        return None;
    }
    let slope = sxy / sxx;
    let r2 = (sxy * sxy) / (sxx * syy);
    let minutes = span as f64 / 60_000.0;
    let grown = slope * minutes;
    (slope > 0.0 && grown >= MIN_GROWTH_BYTES && r2 >= MIN_R_SQUARED).then_some(Growth {
        bytes_per_minute: slope,
        grown_bytes: grown,
        observed_minutes: minutes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    fn feed(t: &mut GrowthTracker, minutes: i64, f: impl Fn(i64) -> u64) -> Option<Growth> {
        let mut out = None;
        for s in 0..=(minutes * 4) {
            let ms = s * 15_000;
            out = t.observe(1, ms, Some(f(ms)));
        }
        out
    }

    #[test]
    fn steady_growth_over_ten_minutes_is_flagged() {
        let mut t = GrowthTracker::default();
        // +10 MiB por minuto, 12 minutos
        let g = feed(&mut t, 12, |ms| 200 * MIB + (ms as u64 / 6000) * MIB).expect("indício");
        assert!((g.bytes_per_minute / MIB as f64 - 10.0).abs() < 0.5);
        assert!(g.grown_bytes > 100.0 * MIB as f64);
    }

    #[test]
    fn too_short_a_window_says_nothing() {
        let mut t = GrowthTracker::default();
        assert!(feed(&mut t, 8, |ms| 200 * MIB + (ms as u64 / 6000) * MIB).is_none());
    }

    #[test]
    fn flat_or_noisy_memory_is_not_flagged() {
        let mut t = GrowthTracker::default();
        assert!(feed(&mut t, 12, |_| 300 * MIB).is_none());
        let mut t = GrowthTracker::default();
        // sobe e desce: R² baixo
        assert!(
            feed(&mut t, 12, |ms| (300 + ((ms / 15_000) % 8) as u64 * 20)
                * MIB)
            .is_none()
        );
    }

    #[test]
    fn small_growth_is_not_flagged() {
        let mut t = GrowthTracker::default();
        // 0,1 MiB por minuto: ~1,2 MiB em 12 minutos
        assert!(feed(&mut t, 12, |ms| 200 * MIB
            + (ms as u64) * (MIB / 10) / 60_000)
        .is_none());
    }

    #[test]
    fn missing_reading_resets_the_history() {
        let mut t = GrowthTracker::default();
        feed(&mut t, 12, |ms| 200 * MIB + (ms as u64 / 6000) * MIB);
        assert!(t.observe(1, 12 * 60_000 + 15_000, None).is_none());
        assert!(t
            .observe(1, 12 * 60_000 + 30_000, Some(900 * MIB))
            .is_none());
    }

    #[test]
    fn reused_pid_with_a_big_drop_starts_over() {
        let mut t = GrowthTracker::default();
        feed(&mut t, 12, |ms| 800 * MIB + (ms as u64 / 6000) * MIB);
        assert!(t.observe(1, 13 * 60_000, Some(10 * MIB)).is_none());
    }

    #[test]
    fn processes_are_tracked_independently_and_forgotten_when_gone() {
        let mut t = GrowthTracker::default();
        for s in 0..=48 {
            let ms = s * 15_000;
            t.observe(1, ms, Some(200 * MIB + (ms as u64 / 6000) * MIB));
            t.observe(2, ms, Some(300 * MIB));
        }
        assert!(t
            .observe(1, 49 * 15_000, Some(200 * MIB + (49 * 15_000 / 6000) * MIB))
            .is_some());
        assert!(t.observe(2, 49 * 15_000, Some(300 * MIB)).is_none());
        t.retain_alive(&[2]);
        assert!(t.observe(1, 50 * 15_000, Some(500 * MIB)).is_none());
    }
}

#[cfg(test)]
mod progress_tests {
    use super::*;

    #[test]
    fn progress_reports_span_and_delta_before_the_rule_is_met() {
        let mut t = GrowthTracker::default();
        let mib = 1024 * 1024u64;
        assert!(t.progress(7).is_none());
        t.observe(7, 0, Some(100 * mib));
        assert!(t.progress(7).is_none(), "uma leitura só não é andamento");
        t.observe(7, 4 * 60_000, Some(108 * mib));
        let p = t.progress(7).expect("andamento");
        assert!((p.span_minutes - 4.0).abs() < 1e-9);
        assert!((p.delta_bytes - (8 * mib) as f64).abs() < 1e-9);
    }
}

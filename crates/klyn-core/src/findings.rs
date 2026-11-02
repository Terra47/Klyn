//! Regras dos "achados" do Painel. Cada achado tem regra e limite explícitos, mostrados ao
//! usuário; nada de alerta sem critério. Lógica pura: quem amostra fica fora do núcleo.

/// Limite de uso (em %) acima do qual um achado de CPU, memória ou disco pode surgir.
pub const HIGH_USAGE_PERCENT: f64 = 90.0;
/// Há quanto tempo, sem interrupção, CPU e memória precisam passar do limite.
pub const SUSTAINED_MS: i64 = 5 * 60 * 1000;

/// Acompanha se um valor ficou acima de um limite, sem interrupção, por um tempo mínimo.
/// Leitura ausente (`None`) reinterpreta o histórico como desconhecido e reinicia a contagem:
/// não se afirma que algo ficou alto durante um intervalo sem dado.
#[derive(Debug, Clone)]
pub struct SustainedTracker {
    threshold: f64,
    duration_ms: i64,
    since_ms: Option<i64>,
}

/// Valor mantido acima do limite desde `since_ms`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sustained {
    pub since_ms: i64,
    pub current: f64,
}

impl SustainedTracker {
    pub fn new(threshold: f64, duration_ms: i64) -> Self {
        Self {
            threshold,
            duration_ms,
            since_ms: None,
        }
    }

    /// Registra uma amostra. Devolve `Some` quando o valor ficou acima do limite (estritamente)
    /// por pelo menos `duration_ms`.
    pub fn observe(&mut self, timestamp_ms: i64, value: Option<f64>) -> Option<Sustained> {
        let Some(v) = value.filter(|v| v.is_finite()) else {
            self.since_ms = None;
            return None;
        };
        if v <= self.threshold {
            self.since_ms = None;
            return None;
        }
        let since = *self.since_ms.get_or_insert(timestamp_ms);
        (timestamp_ms - since >= self.duration_ms).then_some(Sustained {
            since_ms: since,
            current: v,
        })
    }
}

/// Disco quase cheio: regra instantânea (o espaço não "oscila" em segundos).
pub fn disk_almost_full(used_percent: f64) -> bool {
    used_percent.is_finite() && used_percent > HIGH_USAGE_PERCENT
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    #[test]
    fn needs_the_full_duration_above_the_threshold() {
        let mut t = SustainedTracker::new(90.0, 5 * MIN);
        assert!(t.observe(0, Some(95.0)).is_none());
        assert!(t.observe(4 * MIN, Some(95.0)).is_none());
        let s = t.observe(5 * MIN, Some(96.0)).expect("5 min acima");
        assert_eq!(s.since_ms, 0);
        assert_eq!(s.current, 96.0);
    }

    #[test]
    fn a_dip_below_or_equal_resets_the_clock() {
        let mut t = SustainedTracker::new(90.0, 5 * MIN);
        t.observe(0, Some(99.0));
        assert!(
            t.observe(3 * MIN, Some(90.0)).is_none(),
            "igual ao limite não conta"
        );
        assert!(t.observe(5 * MIN, Some(99.0)).is_none(), "recomeça do zero");
        assert!(t.observe(10 * MIN, Some(99.0)).is_some());
    }

    #[test]
    fn missing_or_non_finite_readings_reset_instead_of_assuming() {
        let mut t = SustainedTracker::new(90.0, MIN);
        t.observe(0, Some(99.0));
        assert!(t.observe(30_000, None).is_none());
        assert!(t.observe(MIN, Some(99.0)).is_none(), "contagem reiniciada");
        assert!(t.observe(2 * MIN, Some(f64::NAN)).is_none());
        assert!(t.observe(3 * MIN, Some(99.0)).is_none());
    }

    #[test]
    fn disk_rule_is_strict_and_ignores_nan() {
        assert!(!disk_almost_full(90.0));
        assert!(disk_almost_full(90.1));
        assert!(!disk_almost_full(f64::NAN));
    }
}

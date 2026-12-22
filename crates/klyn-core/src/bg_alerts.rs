//! Alertas em segundo plano (temperatura alta e disco com problema). Regras puras: quem lê o
//! sistema e quem mostra o aviso ficam fora. Só alerta com leitura medida; leitura indisponível
//! nunca vira alerta. Um aviso só repete depois de a condição sumir e voltar, ou após 6 horas.

use std::collections::HashMap;

/// Limites de temperatura aceitos, em °C (a interface oferece só estes).
pub const TEMP_LIMITS: &[u32] = &[75, 80, 85, 90, 95];
/// A temperatura precisa ficar neste tempo acima do limite para avisar (picos curtos são normais).
pub const SUSTAINED_MS: i64 = 60_000;
/// Para a condição "sumir" a temperatura tem de cair este tanto abaixo do limite.
pub const HYSTERESIS_C: f64 = 5.0;
pub const REMIND_MS: i64 = 6 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgAlertConfig {
    pub enabled: bool,
    pub cpu_temp_limit: u32,
    pub gpu_temp_limit: u32,
    pub disk_health: bool,
}

impl Default for BgAlertConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            cpu_temp_limit: 90,
            gpu_temp_limit: 85,
            disk_health: true,
        }
    }
}

impl BgAlertConfig {
    pub fn sanitized(mut self) -> Self {
        let d = Self::default();
        if !TEMP_LIMITS.contains(&self.cpu_temp_limit) {
            self.cpu_temp_limit = d.cpu_temp_limit;
        }
        if !TEMP_LIMITS.contains(&self.gpu_temp_limit) {
            self.gpu_temp_limit = d.gpu_temp_limit;
        }
        self
    }

    pub fn to_settings(&self) -> Vec<(&'static str, String)> {
        let f = |b: bool| if b { "1" } else { "0" }.to_owned();
        vec![
            ("bgalert_enabled", f(self.enabled)),
            ("bgalert_cpu_temp", self.cpu_temp_limit.to_string()),
            ("bgalert_gpu_temp", self.gpu_temp_limit.to_string()),
            ("bgalert_disk_health", f(self.disk_health)),
        ]
    }

    pub fn from_settings(get: &dyn Fn(&str) -> Option<String>) -> Self {
        let d = Self::default();
        let num = |k: &str, def: u32| get(k).and_then(|v| v.parse().ok()).unwrap_or(def);
        Self {
            enabled: get("bgalert_enabled").as_deref() == Some("1"),
            cpu_temp_limit: num("bgalert_cpu_temp", d.cpu_temp_limit),
            gpu_temp_limit: num("bgalert_gpu_temp", d.gpu_temp_limit),
            disk_health: get("bgalert_disk_health").map_or(d.disk_health, |v| v == "1"),
        }
        .sanitized()
    }
}

/// Um aviso a mostrar.
#[derive(Debug, Clone, PartialEq)]
pub struct BgAlert {
    /// `cpuTemp`, `gpuTemp`, `diskWarning` ou `diskFailing`.
    pub kind: &'static str,
    /// Disco, quando for o caso.
    pub subject: Option<String>,
    /// Valor medido (°C) e limite; ausentes nos avisos de disco.
    pub value: Option<f64>,
    pub limit: Option<f64>,
}

/// Estado de saúde de um disco, como o sistema classifica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskState {
    Healthy,
    Warning,
    Unhealthy,
    Unknown,
}

#[derive(Debug, Default)]
pub struct BgAlertEngine {
    /// Desde quando cada temperatura está acima do limite.
    above_since: HashMap<&'static str, i64>,
    /// Chaves ativas e quando avisaram pela última vez.
    notified: HashMap<String, i64>,
}

impl BgAlertEngine {
    fn due(&mut self, key: &str, now: i64) -> bool {
        match self.notified.get(key) {
            Some(last) if now - last < REMIND_MS => false,
            _ => {
                self.notified.insert(key.to_owned(), now);
                true
            }
        }
    }

    fn temp(
        &mut self,
        kind: &'static str,
        now: i64,
        celsius: Option<f64>,
        limit: u32,
    ) -> Option<BgAlert> {
        let limit_f = f64::from(limit);
        let Some(c) = celsius.filter(|c| c.is_finite()) else {
            // Sem leitura: não alerta e não esquece o estado atual.
            return None;
        };
        if c < limit_f - HYSTERESIS_C {
            self.above_since.remove(kind);
            self.notified.remove(kind);
            return None;
        }
        if c < limit_f {
            // Faixa de histerese: mantém o estado, sem contar tempo novo.
            return None;
        }
        let since = *self.above_since.entry(kind).or_insert(now);
        if now - since >= SUSTAINED_MS && self.due(kind, now) {
            return Some(BgAlert {
                kind,
                subject: None,
                value: Some(c),
                limit: Some(limit_f),
            });
        }
        None
    }

    /// Passada de temperatura (CPU e GPU). `None` = leitura indisponível.
    pub fn observe_temps(
        &mut self,
        cfg: &BgAlertConfig,
        now_ms: i64,
        cpu: Option<f64>,
        gpu: Option<f64>,
    ) -> Vec<BgAlert> {
        if !cfg.enabled {
            return Vec::new();
        }
        let mut out = Vec::new();
        out.extend(self.temp("cpuTemp", now_ms, cpu, cfg.cpu_temp_limit));
        out.extend(self.temp("gpuTemp", now_ms, gpu, cfg.gpu_temp_limit));
        out
    }

    /// Passada de saúde dos discos: `(nome, estado)`. Disco `Unknown` nunca alerta.
    pub fn observe_disks(
        &mut self,
        cfg: &BgAlertConfig,
        now_ms: i64,
        disks: &[(String, DiskState)],
    ) -> Vec<BgAlert> {
        if !cfg.enabled || !cfg.disk_health {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut active = Vec::new();
        for (name, state) in disks {
            let kind = match state {
                DiskState::Unhealthy => "diskFailing",
                DiskState::Warning => "diskWarning",
                DiskState::Healthy | DiskState::Unknown => continue,
            };
            let key = format!("{kind}:{name}");
            active.push(key.clone());
            if self.due(&key, now_ms) {
                out.push(BgAlert {
                    kind,
                    subject: Some(name.clone()),
                    value: None,
                    limit: None,
                });
            }
        }
        self.notified
            .retain(|k, _| !k.starts_with("disk") || active.contains(k));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> BgAlertConfig {
        BgAlertConfig {
            enabled: true,
            ..BgAlertConfig::default()
        }
    }

    #[test]
    fn off_by_default_and_never_alerts_when_off() {
        assert!(!BgAlertConfig::from_settings(&|_| None).enabled);
        let mut e = BgAlertEngine::default();
        let off = BgAlertConfig::default();
        assert!(e.observe_temps(&off, 0, Some(99.0), Some(99.0)).is_empty());
        assert!(e
            .observe_disks(&off, 0, &[("d".into(), DiskState::Unhealthy)])
            .is_empty());
    }

    #[test]
    fn temperature_needs_to_stay_high_for_a_minute() {
        let mut e = BgAlertEngine::default();
        let c = on();
        assert!(e.observe_temps(&c, 0, Some(95.0), None).is_empty());
        assert!(e.observe_temps(&c, 30_000, Some(95.0), None).is_empty());
        let a = e.observe_temps(&c, 60_000, Some(96.0), None);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].kind, "cpuTemp");
        assert_eq!(a[0].value, Some(96.0));
        // não repete enquanto continua alto
        assert!(e.observe_temps(&c, 120_000, Some(96.0), None).is_empty());
    }

    #[test]
    fn spike_that_drops_resets_the_clock_and_hysteresis_holds_state() {
        let mut e = BgAlertEngine::default();
        let c = on();
        e.observe_temps(&c, 0, Some(95.0), None);
        e.observe_temps(&c, 20_000, Some(70.0), None);
        assert!(e.observe_temps(&c, 70_000, Some(95.0), None).is_empty());
        let a = e.observe_temps(&c, 130_000, Some(95.0), None);
        assert_eq!(a.len(), 1);
        // 87 °C está na faixa de histerese (85 a 90): não limpa nem reavisa
        assert!(e.observe_temps(&c, 200_000, Some(87.0), None).is_empty());
        assert!(e.observe_temps(&c, 260_000, Some(95.0), None).is_empty());
    }

    #[test]
    fn reminds_after_six_hours_and_after_recovering() {
        let mut e = BgAlertEngine::default();
        let c = on();
        e.observe_temps(&c, 0, Some(95.0), None);
        assert_eq!(e.observe_temps(&c, 60_000, Some(95.0), None).len(), 1);
        assert_eq!(
            e.observe_temps(&c, 60_000 + REMIND_MS, Some(95.0), None)
                .len(),
            1
        );
        let t = 60_000 + REMIND_MS;
        e.observe_temps(&c, t + 1000, Some(60.0), None);
        e.observe_temps(&c, t + 2000, Some(95.0), None);
        assert_eq!(e.observe_temps(&c, t + 62_000, Some(95.0), None).len(), 1);
    }

    #[test]
    fn unavailable_reading_never_alerts() {
        let mut e = BgAlertEngine::default();
        let c = on();
        for t in 0..10 {
            assert!(e.observe_temps(&c, t * 60_000, None, None).is_empty());
        }
    }

    #[test]
    fn disks_alert_once_and_unknown_is_ignored() {
        let mut e = BgAlertEngine::default();
        let c = on();
        let d = [
            ("A".to_owned(), DiskState::Warning),
            ("B".to_owned(), DiskState::Unknown),
            ("C".to_owned(), DiskState::Unhealthy),
        ];
        let a = e.observe_disks(&c, 0, &d);
        assert_eq!(
            a.iter().map(|x| x.kind).collect::<Vec<_>>(),
            ["diskWarning", "diskFailing"]
        );
        assert!(e.observe_disks(&c, 1000, &d).is_empty());
        e.observe_disks(&c, 2000, &[("A".to_owned(), DiskState::Healthy)]);
        assert_eq!(e.observe_disks(&c, 3000, &d).len(), 2);
    }

    #[test]
    fn settings_round_trip_and_bad_limits_fall_back() {
        let c = BgAlertConfig {
            enabled: true,
            cpu_temp_limit: 80,
            gpu_temp_limit: 95,
            disk_health: false,
        };
        let m: HashMap<_, _> = c.to_settings().into_iter().collect();
        assert_eq!(BgAlertConfig::from_settings(&|k| m.get(k).cloned()), c);
        let bad = BgAlertConfig::from_settings(&|k| (k == "bgalert_cpu_temp").then(|| "12".into()));
        assert_eq!(bad.cpu_temp_limit, 90);
    }
}

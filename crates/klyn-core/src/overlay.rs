//! Overlay próprio do Klyn: regras puras das opções. O overlay é uma janela comum do Klyn,
//! transparente e que deixa o clique passar; não injeta nada no jogo. Desligado por padrão.

pub const METRICS: &[&str] = &["cpu", "gpu", "ram", "cpuTemp", "gpuTemp"];
pub const CORNERS: &[&str] = &["topRight", "topLeft", "bottomRight", "bottomLeft"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayConfig {
    pub enabled: bool,
    pub corner: String,
    /// Medidas mostradas, em ordem fixa (a ordem de `METRICS`).
    pub metrics: Vec<String>,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            corner: "topRight".into(),
            metrics: METRICS.iter().map(|m| (*m).to_owned()).collect(),
        }
    }
}

impl OverlayConfig {
    /// Aceita só valores conhecidos; o resto volta ao padrão.
    pub fn sanitized(mut self) -> Self {
        if !CORNERS.contains(&self.corner.as_str()) {
            self.corner = "topRight".into();
        }
        self.metrics = METRICS
            .iter()
            .filter(|m| self.metrics.iter().any(|x| x == *m))
            .map(|m| (*m).to_owned())
            .collect();
        self
    }

    pub fn to_settings(&self) -> Vec<(&'static str, String)> {
        vec![
            (
                "overlay_enabled",
                if self.enabled { "1" } else { "0" }.into(),
            ),
            ("overlay_corner", self.corner.clone()),
            ("overlay_metrics", self.metrics.join(",")),
        ]
    }

    pub fn from_settings(get: &dyn Fn(&str) -> Option<String>) -> Self {
        let d = Self::default();
        Self {
            enabled: get("overlay_enabled").as_deref() == Some("1"),
            corner: get("overlay_corner").unwrap_or(d.corner),
            metrics: get("overlay_metrics")
                .map(|v| {
                    v.split(',')
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or(d.metrics),
        }
        .sanitized()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default() {
        assert!(!OverlayConfig::from_settings(&|_| None).enabled);
    }

    #[test]
    fn unknown_values_are_dropped_and_order_is_fixed() {
        let c = OverlayConfig {
            enabled: true,
            corner: "meio".into(),
            metrics: vec!["gpu".into(), "lixo".into(), "cpu".into()],
        }
        .sanitized();
        assert_eq!(c.corner, "topRight");
        assert_eq!(c.metrics, vec!["cpu", "gpu"]);
    }

    #[test]
    fn settings_round_trip() {
        let c = OverlayConfig {
            enabled: true,
            corner: "bottomLeft".into(),
            metrics: vec!["cpu".into(), "ram".into()],
        };
        let m: std::collections::HashMap<_, _> = c.to_settings().into_iter().collect();
        assert_eq!(OverlayConfig::from_settings(&|k| m.get(k).cloned()), c);
    }

    #[test]
    fn empty_metric_list_is_kept_empty() {
        let c = OverlayConfig::from_settings(&|k| (k == "overlay_metrics").then(String::new));
        assert!(c.metrics.is_empty());
    }
}

//! Overlay próprio do Klyn: regras puras das opções. O overlay é uma janela comum do Klyn,
//! transparente e que deixa o clique passar; não injeta nada no jogo. Desligado por padrão.

pub const METRICS: &[&str] = &["cpu", "gpu", "ram", "cpuTemp", "gpuTemp"];
pub const CORNERS: &[&str] = &["topRight", "topLeft", "bottomRight", "bottomLeft"];
pub const LAYOUTS: &[&str] = &["detailed", "compact"];
pub const TEXT_SIZES: &[&str] = &["small", "medium", "large"];
/// Opacidade do fundo, em porcentagem.
pub const OPACITIES: &[u32] = &[0, 45, 72, 90, 100];
/// Margem até a borda da tela, em pixels lógicos.
pub const MARGINS: &[u32] = &[8, 16, 32, 64];
/// Intervalo entre leituras, em ms.
pub const INTERVALS_MS: &[u32] = &[500, 1000, 2000];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayConfig {
    pub enabled: bool,
    pub corner: String,
    /// Medidas mostradas, em ordem fixa (a ordem de `METRICS`).
    pub metrics: Vec<String>,
    /// `detailed` (uma medida por linha) ou `compact` (tudo numa linha).
    pub layout: String,
    pub text_size: String,
    pub opacity: u32,
    pub margin: u32,
    pub interval_ms: u32,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            corner: "topRight".into(),
            metrics: METRICS.iter().map(|m| (*m).to_owned()).collect(),
            layout: "detailed".into(),
            text_size: "medium".into(),
            opacity: 72,
            margin: 16,
            interval_ms: 1000,
        }
    }
}

impl OverlayConfig {
    /// Aceita só valores conhecidos; o resto volta ao padrão.
    pub fn sanitized(mut self) -> Self {
        if !CORNERS.contains(&self.corner.as_str()) {
            self.corner = "topRight".into();
        }
        let d = Self::default();
        if !LAYOUTS.contains(&self.layout.as_str()) {
            self.layout = d.layout;
        }
        if !TEXT_SIZES.contains(&self.text_size.as_str()) {
            self.text_size = d.text_size;
        }
        if !OPACITIES.contains(&self.opacity) {
            self.opacity = d.opacity;
        }
        if !MARGINS.contains(&self.margin) {
            self.margin = d.margin;
        }
        if !INTERVALS_MS.contains(&self.interval_ms) {
            self.interval_ms = d.interval_ms;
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
            ("overlay_layout", self.layout.clone()),
            ("overlay_text_size", self.text_size.clone()),
            ("overlay_opacity", self.opacity.to_string()),
            ("overlay_margin", self.margin.to_string()),
            ("overlay_interval_ms", self.interval_ms.to_string()),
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
            layout: get("overlay_layout").unwrap_or(d.layout),
            text_size: get("overlay_text_size").unwrap_or(d.text_size),
            opacity: get("overlay_opacity")
                .and_then(|v| v.parse().ok())
                .unwrap_or(d.opacity),
            margin: get("overlay_margin")
                .and_then(|v| v.parse().ok())
                .unwrap_or(d.margin),
            interval_ms: get("overlay_interval_ms")
                .and_then(|v| v.parse().ok())
                .unwrap_or(d.interval_ms),
        }
        .sanitized()
    }
}

/// Tamanho da janela (pixels lógicos) para as opções. A interface usa as mesmas medidas de fonte
/// e de linha, por isso elas ficam definidas aqui, uma vez só.
pub fn dimensions(cfg: &OverlayConfig) -> (f64, f64) {
    let (font, line, width) = match cfg.text_size.as_str() {
        "small" => (11.0, 16.0, 190.0),
        "large" => (14.0, 21.0, 250.0),
        _ => (12.0, 18.0, 215.0),
    };
    let n = cfg.metrics.len().max(1) as f64;
    if cfg.layout == "compact" {
        (n * font * 7.2 + 24.0, line + 12.0)
    } else {
        (width, line * n + 12.0)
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
            layout: "x".into(),
            text_size: "gigante".into(),
            opacity: 33,
            margin: 5,
            interval_ms: 1,
            ..OverlayConfig::default()
        }
        .sanitized();
        assert_eq!(c.layout, "detailed");
        assert_eq!(c.text_size, "medium");
        assert_eq!((c.opacity, c.margin, c.interval_ms), (72, 16, 1000));
        assert_eq!(c.corner, "topRight");
        assert_eq!(c.metrics, vec!["cpu", "gpu"]);
    }

    #[test]
    fn settings_round_trip() {
        let c = OverlayConfig {
            enabled: true,
            corner: "bottomLeft".into(),
            metrics: vec!["cpu".into(), "ram".into()],
            layout: "compact".into(),
            text_size: "large".into(),
            opacity: 90,
            margin: 32,
            interval_ms: 2000,
        };
        let m: std::collections::HashMap<_, _> = c.to_settings().into_iter().collect();
        assert_eq!(OverlayConfig::from_settings(&|k| m.get(k).cloned()), c);
    }

    #[test]
    fn dimensions_follow_layout_and_size() {
        let mut c = OverlayConfig::default();
        let (w, h) = dimensions(&c);
        assert!(w > 0.0 && h > 18.0 * 4.0);
        c.layout = "compact".into();
        let (cw, ch) = dimensions(&c);
        assert!(cw > w && ch < h);
        c.metrics.clear();
        assert!(dimensions(&c).0 > 0.0);
    }

    #[test]
    fn empty_metric_list_is_kept_empty() {
        let c = OverlayConfig::from_settings(&|k| (k == "overlay_metrics").then(String::new));
        assert!(c.metrics.is_empty());
    }
}

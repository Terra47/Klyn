//! Overlay próprio (Windows). Desligado por padrão. É uma janela do próprio Klyn: transparente,
//! sempre no topo, sem foco e com o clique atravessando. Não injeta DLL, não faz hook em API
//! gráfica, não lê a memória de outro processo e não usa driver. Por isso não aparece sobre jogos
//! em tela cheia exclusiva (só em janela e em tela cheia sem borda).

use super::JournalState;
use crate::dto::{OverlayConfigDto, OverlayDto};
use klyn_core::overlay::OverlayConfig;
use klyn_store::Store;
use tauri::State;

#[cfg(windows)]
pub const LABEL: &str = "overlay";
#[cfg(windows)]
const SAMPLE_EVENT: &str = "klyn-overlay-sample";

fn load(store: &Store) -> OverlayConfig {
    OverlayConfig::from_settings(&|k| store.get_setting(k).ok().flatten())
}

impl From<&OverlayConfig> for OverlayConfigDto {
    fn from(c: &OverlayConfig) -> Self {
        Self {
            enabled: c.enabled,
            corner: c.corner.clone(),
            metrics: c.metrics.clone(),
            layout: c.layout.clone(),
            text_size: c.text_size.clone(),
            opacity: c.opacity,
            margin: c.margin,
            interval_ms: c.interval_ms,
        }
    }
}

fn dto(cfg: &OverlayConfig) -> OverlayDto {
    OverlayDto {
        supported: cfg!(windows),
        config: cfg.into(),
    }
}

#[cfg(windows)]
mod window {
    use super::*;
    use tauri::{Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

    fn place(app: &tauri::AppHandle, win: &tauri::WebviewWindow, cfg: &OverlayConfig) {
        let Ok(Some(mon)) = app.primary_monitor() else {
            return;
        };
        let scale = mon.scale_factor();
        let (lw, lh) = klyn_core::overlay::dimensions(cfg);
        let (w, h) = (lw * scale, lh * scale);
        let m = f64::from(cfg.margin) * scale;
        let (mx, my) = (f64::from(mon.position().x), f64::from(mon.position().y));
        let (mw, mh) = (f64::from(mon.size().width), f64::from(mon.size().height));
        let x = if cfg.corner.ends_with("Left") {
            mx + m
        } else {
            mx + mw - w - m
        };
        let y = if cfg.corner.starts_with("top") {
            my + m
        } else {
            my + mh - h - m
        };
        let _ = win.set_size(tauri::LogicalSize::new(lw, lh));
        let _ = win.set_position(PhysicalPosition::new(x as i32, y as i32));
    }

    pub fn apply(app: &tauri::AppHandle, cfg: &OverlayConfig) {
        let existing = app.get_webview_window(LABEL);
        if !cfg.enabled || cfg.metrics.is_empty() {
            if let Some(w) = existing {
                let _ = w.destroy();
            }
            return;
        }
        if let Some(w) = existing {
            place(app, &w, cfg);
            return;
        }
        let built =
            WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html#/overlay".into()))
                .title("Klyn")
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .focused(false)
                .focusable(false)
                .inner_size(
                    klyn_core::overlay::dimensions(cfg).0,
                    klyn_core::overlay::dimensions(cfg).1,
                )
                .build();
        if let Ok(w) = built {
            let _ = w.set_ignore_cursor_events(true);
            place(app, &w, cfg);
        }
    }

    #[derive(Clone, serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    struct SamplePayload {
        fps: Option<f64>,
        cpu: Option<f64>,
        gpu: Option<f64>,
        ram: Option<f64>,
        cpu_temp: Option<f64>,
        gpu_temp: Option<f64>,
        metrics: Vec<String>,
        layout: String,
        text_size: String,
        opacity: u32,
    }

    /// Um laço leve (1 s) que só mede enquanto a janela do overlay existe.
    pub fn spawn(app: tauri::AppHandle) {
        std::thread::spawn(move || {
            let Ok(metrics) = crate::platform::system_metrics() else {
                return;
            };
            let mut n: u32 = 0;
            let mut last_temps = (None, None);
            loop {
                let journal = app.state::<JournalState>();
                let cfg = crate::focus::with_store(&journal, |s| Ok(load(s))).unwrap_or_default();
                std::thread::sleep(std::time::Duration::from_millis(u64::from(cfg.interval_ms)));
                if app.get_webview_window(LABEL).is_none() {
                    n = 0;
                    continue;
                }
                // Temperatura a cada ~5 s, qualquer que seja o intervalo (pode passar pelo WMI).
                let every = (5000 / cfg.interval_ms.max(1)).max(1);
                let with_temps = n.is_multiple_of(every);
                let s = crate::game_session::read_sample(metrics.as_ref(), with_temps);
                if with_temps {
                    last_temps = (s.cpu_celsius, s.gpu_celsius);
                }
                n = n.wrapping_add(1);
                let _ = app.emit_to(
                    LABEL,
                    SAMPLE_EVENT,
                    SamplePayload {
                        fps: s.fps,
                        cpu: s.cpu_percent,
                        gpu: s.gpu_percent,
                        ram: s.ram_percent,
                        cpu_temp: last_temps.0,
                        gpu_temp: last_temps.1,
                        metrics: cfg.metrics,
                        layout: cfg.layout,
                        text_size: cfg.text_size,
                        opacity: cfg.opacity,
                    },
                );
            }
        });
    }
}

/// Liga o overlay conforme as opções guardadas. Em outros sistemas não faz nada.
pub fn boot(app: &tauri::AppHandle) {
    #[cfg(windows)]
    {
        use tauri::Manager;
        let journal = app.state::<JournalState>();
        let cfg = crate::focus::with_store(&journal, |s| Ok(load(s))).unwrap_or_default();
        window::apply(app, &cfg);
        window::spawn(app.clone());
    }
    #[cfg(not(windows))]
    let _ = app;
}

/// Fecha o overlay (ao sair do Klyn, para o processo não ficar vivo só por causa dele).
pub fn close(app: &tauri::AppHandle) {
    #[cfg(windows)]
    {
        use tauri::Manager;
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.destroy();
        }
    }
    #[cfg(not(windows))]
    let _ = app;
}

#[tauri::command]
#[specta::specta]
pub async fn overlay_get(journal: State<'_, JournalState>) -> Result<OverlayDto, String> {
    crate::focus::with_store(&journal, |s| Ok(dto(&load(s))))
}

#[tauri::command]
#[specta::specta]
pub async fn overlay_set(
    input: OverlayConfigDto,
    app: tauri::AppHandle,
    journal: State<'_, JournalState>,
) -> Result<OverlayDto, String> {
    let cfg = OverlayConfig {
        enabled: input.enabled,
        corner: input.corner,
        metrics: input.metrics,
        layout: input.layout,
        text_size: input.text_size,
        opacity: input.opacity,
        margin: input.margin,
        interval_ms: input.interval_ms,
    }
    .sanitized();
    crate::focus::with_store(&journal, |s| {
        for (k, v) in cfg.to_settings() {
            s.set_setting(k, &v).map_err(|e| e.to_string())?;
        }
        Ok(())
    })?;
    #[cfg(windows)]
    {
        let app = app.clone();
        let c = cfg.clone();
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || window::apply(&handle, &c));
    }
    #[cfg(not(windows))]
    let _ = app;
    Ok(dto(&cfg))
}

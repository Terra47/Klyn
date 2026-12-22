//! Alertas em segundo plano (Windows): temperatura alta e disco com problema, mesmo com a janela
//! escondida na bandeja. Desligado por padrão. Só lê o que o Klyn já lê (temperatura e saúde dos
//! discos); a decisão de avisar fica em `klyn_core::bg_alerts`. O texto do aviso é montado pela
//! interface (que tem os idiomas), por isso o aviso sai daqui como evento.

use super::JournalState;
use crate::dto::{BgAlertConfigDto, BgAlertsDto};
use klyn_core::bg_alerts::BgAlertConfig;
use klyn_store::Store;
use tauri::State;

/// Evento com um aviso a mostrar.
#[cfg(windows)]
pub const ALERT_EVENT: &str = "klyn-bg-alert";

fn load(store: &Store) -> BgAlertConfig {
    BgAlertConfig::from_settings(&|k| store.get_setting(k).ok().flatten())
}

impl From<&BgAlertConfig> for BgAlertConfigDto {
    fn from(c: &BgAlertConfig) -> Self {
        Self {
            enabled: c.enabled,
            cpu_temp_limit: c.cpu_temp_limit,
            gpu_temp_limit: c.gpu_temp_limit,
            disk_health: c.disk_health,
        }
    }
}

fn dto(c: &BgAlertConfig) -> BgAlertsDto {
    BgAlertsDto {
        supported: cfg!(windows),
        config: c.into(),
    }
}

#[cfg(windows)]
mod watcher {
    use super::*;
    use klyn_core::bg_alerts::{BgAlertEngine, DiskState};
    use klyn_platform::model::DiskHealthState;
    use tauri::{Emitter, Manager};

    const POLL: std::time::Duration = std::time::Duration::from_secs(30);
    /// A saúde dos discos muda devagar: lida a cada 20 passadas (10 minutos).
    const DISKS_EVERY: u32 = 20;

    pub fn spawn(app: tauri::AppHandle) {
        std::thread::spawn(move || {
            let mut engine = BgAlertEngine::default();
            let mut n: u32 = 0;
            loop {
                std::thread::sleep(POLL);
                let journal = app.state::<JournalState>();
                let cfg = crate::focus::with_store(&journal, |s| Ok(load(s))).unwrap_or_default();
                if !cfg.enabled {
                    n = 0;
                    continue;
                }
                let now = crate::now_ms() as i64;
                let mut alerts = Vec::new();
                if let Some(src) = crate::platform::temperature_source() {
                    let t = klyn_core::temperature::summarize(src.scan());
                    alerts.extend(engine.observe_temps(
                        &cfg,
                        now,
                        t.cpu.map(|r| r.celsius),
                        t.gpu.map(|r| r.celsius),
                    ));
                }
                if cfg.disk_health && n.is_multiple_of(DISKS_EVERY) {
                    if let Ok(disks) = crate::platform::disk_health_source().disk_health() {
                        let list: Vec<(String, DiskState)> = disks
                            .into_iter()
                            .map(|d| {
                                let s = match d.health {
                                    DiskHealthState::Healthy => DiskState::Healthy,
                                    DiskHealthState::Warning => DiskState::Warning,
                                    DiskHealthState::Unhealthy => DiskState::Unhealthy,
                                    DiskHealthState::Unknown => DiskState::Unknown,
                                };
                                (d.name, s)
                            })
                            .collect();
                        alerts.extend(engine.observe_disks(&cfg, now, &list));
                    }
                }
                n = n.wrapping_add(1);
                for a in alerts {
                    let _ = app.emit(
                        ALERT_EVENT,
                        crate::dto::BgAlertEventDto {
                            kind: a.kind.to_owned(),
                            subject: a.subject,
                            value: a.value,
                            limit: a.limit,
                        },
                    );
                }
            }
        });
    }
}

/// Liga o vigia (Windows). Em outros sistemas não faz nada.
pub fn boot(app: &tauri::AppHandle) {
    #[cfg(windows)]
    watcher::spawn(app.clone());
    #[cfg(not(windows))]
    let _ = app;
}

#[tauri::command]
#[specta::specta]
pub async fn bg_alerts_get(journal: State<'_, JournalState>) -> Result<BgAlertsDto, String> {
    crate::focus::with_store(&journal, |s| Ok(dto(&load(s))))
}

#[tauri::command]
#[specta::specta]
pub async fn bg_alerts_set(
    input: BgAlertConfigDto,
    journal: State<'_, JournalState>,
) -> Result<BgAlertsDto, String> {
    let cfg = BgAlertConfig {
        enabled: input.enabled,
        cpu_temp_limit: input.cpu_temp_limit,
        gpu_temp_limit: input.gpu_temp_limit,
        disk_health: input.disk_health,
    }
    .sanitized();
    crate::focus::with_store(&journal, |s| {
        for (k, v) in cfg.to_settings() {
            s.set_setting(k, &v).map_err(|e| e.to_string())?;
        }
        Ok(dto(&cfg))
    })
}

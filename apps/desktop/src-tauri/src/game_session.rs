//! Relatório de sessão de jogo (Windows). Desligado por padrão. Só lê o sistema pelos mesmos
//! contadores do painel e do Gerenciador de Tarefas: não desenha nada no jogo, não injeta DLL, não
//! lê a memória de outro processo e não usa driver. A decisão do que é "jogo ativo" e o resumo
//! ficam em `klyn_core::game_session`; aqui só se amostra e se guarda.

use super::JournalState;
use crate::dto::{GameSessionDto, GameSessionsDto};
use klyn_core::game_session::{likely_bottleneck, SessionSummary};
use klyn_store::Store;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::State;
#[cfg(windows)]
use tauri::{Emitter, Manager};

const ENABLED_KEY: &str = "game_report_enabled";

/// Evento para a interface atualizar a lista.
#[cfg(windows)]
pub const CHANGED_EVENT: &str = "klyn-game-session-changed";

#[derive(Default)]
pub struct GameSessionState {
    pub running: AtomicBool,
}

fn enabled(store: &Store) -> bool {
    store.get_setting(ENABLED_KEY).ok().flatten().as_deref() == Some("1")
}

fn dto(id: i64, s: &SessionSummary) -> GameSessionDto {
    GameSessionDto {
        id: id as f64,
        started_ms: s.started_ms as f64,
        ended_ms: s.ended_ms as f64,
        duration_seconds: s.duration_ms() as f64 / 1000.0,
        name: s.name.clone(),
        cpu: s.cpu.map(Into::into),
        ram: s.ram.map(Into::into),
        gpu: s.gpu.map(Into::into),
        cpu_temp: s.cpu_temp.map(Into::into),
        gpu_temp: s.gpu_temp.map(Into::into),
        fps: s.fps.map(Into::into),
        bottleneck: likely_bottleneck(s).code().to_owned(),
    }
}

fn view(store: &Store, state: &GameSessionState) -> Result<GameSessionsDto, String> {
    let rows = store.game_sessions_list().map_err(|e| e.to_string())?;
    Ok(GameSessionsDto {
        supported: cfg!(windows),
        enabled: enabled(store),
        running: state.running.load(Ordering::Relaxed),
        sessions: rows
            .iter()
            .filter_map(|r| {
                SessionSummary::decode(r.started_ms, r.ended_ms, &r.summary).map(|s| dto(r.id, &s))
            })
            .collect(),
    })
}

#[tauri::command]
#[specta::specta]
pub async fn game_sessions_get(
    journal: State<'_, JournalState>,
    state: State<'_, GameSessionState>,
) -> Result<GameSessionsDto, String> {
    crate::focus::with_store(&journal, |s| view(s, &state))
}

#[tauri::command]
#[specta::specta]
pub async fn game_sessions_set_enabled(
    enabled: bool,
    journal: State<'_, JournalState>,
    state: State<'_, GameSessionState>,
) -> Result<GameSessionsDto, String> {
    crate::focus::with_store(&journal, |s| {
        s.set_setting(ENABLED_KEY, if enabled { "1" } else { "0" })
            .map_err(|e| e.to_string())?;
        view(s, &state)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn game_session_delete(
    id: f64,
    journal: State<'_, JournalState>,
    state: State<'_, GameSessionState>,
) -> Result<GameSessionsDto, String> {
    crate::focus::with_store(&journal, |s| {
        s.game_session_delete(id as i64)
            .map_err(|e| e.to_string())?;
        view(s, &state)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn game_sessions_clear(
    journal: State<'_, JournalState>,
    state: State<'_, GameSessionState>,
) -> Result<GameSessionsDto, String> {
    crate::focus::with_store(&journal, |s| {
        s.game_sessions_clear().map_err(|e| e.to_string())?;
        view(s, &state)
    })
}

/// Uma leitura do sistema (CPU, memória, GPU e, se pedido, temperaturas). Cada campo falha sozinho.
#[cfg(windows)]
pub(crate) fn read_sample(
    metrics: &dyn klyn_platform::SystemMetrics,
    with_temps: bool,
) -> klyn_core::game_session::Sample {
    let mut s = klyn_core::game_session::Sample::default();
    if let Ok(m) = metrics.cpu_usage() {
        if let klyn_core::Availability::Measured(v) = m.value {
            s.cpu_percent = Some(v);
        }
    }
    if let Ok(m) = metrics.memory() {
        if m.total_bytes > 0 {
            s.ram_percent = Some(m.used_bytes as f64 * 100.0 / m.total_bytes as f64);
        }
    }
    if let Ok(g) = crate::platform::gpu_source().gpu_usage() {
        if let klyn_platform::model::Access::Available(v) = g.utilization_percent {
            s.gpu_percent = Some(v);
        }
    }
    if with_temps {
        if let Some(src) = crate::platform::temperature_source() {
            let t = klyn_core::temperature::summarize(src.scan());
            s.cpu_celsius = t.cpu.map(|r| r.celsius);
            s.gpu_celsius = t.gpu.map(|r| r.celsius);
        }
    }
    s
}

#[cfg(windows)]
mod watcher {
    use super::*;
    use klyn_core::focus::wants_focus;
    use klyn_core::game_session::{Outcome, SessionTracker};

    const POLL: std::time::Duration = std::time::Duration::from_secs(5);
    /// A temperatura passa pelo WMI quando não há leitura rápida; por isso só a cada 2 passadas.
    const TEMP_EVERY: u32 = 2;

    fn process_names() -> Vec<(u32, String)> {
        crate::platform::process_source()
            .processes()
            .map(|l| l.into_iter().map(|p| (p.pid, p.image_name)).collect())
            .unwrap_or_default()
    }

    /// Programa em primeiro plano, só pelo nome do executável.
    fn foreground_name() -> Option<String> {
        let pid = klyn_platform_windows::focus::foreground_process_id()?;
        process_names()
            .into_iter()
            .find(|(p, _)| *p == pid)
            .map(|(_, n)| n)
    }

    pub fn spawn(app: tauri::AppHandle) {
        std::thread::spawn(move || {
            let Ok(metrics) = crate::platform::system_metrics() else {
                return;
            };
            let mut tracker = SessionTracker::default();
            let mut n: u32 = 0;
            loop {
                std::thread::sleep(POLL);
                let journal = app.state::<JournalState>();
                let state = app.state::<GameSessionState>();
                let on = crate::focus::with_store(&journal, |s| Ok(enabled(s))).unwrap_or(false);
                if !on && !tracker.is_running() {
                    continue;
                }
                // Ligado: há jogo se tela cheia ou programa da lista "em foco" aberto. Desligado
                // no meio da sessão: encerra e grava o que já foi medido.
                let active = if on {
                    let cfg =
                        crate::focus::with_store(&journal, |s| Ok(crate::focus::load_config(s)))
                            .unwrap_or_default();
                    let names = process_names();
                    let views: Vec<_> = names
                        .iter()
                        .map(|(pid, name)| klyn_core::focus::ProcView {
                            pid: *pid,
                            name: name.clone(),
                            path: None,
                        })
                        .collect();
                    let full = klyn_platform_windows::focus::fullscreen_active();
                    wants_focus(&views, &cfg, full).then(|| {
                        cfg.focus_apps
                            .iter()
                            .find(|a| names.iter().any(|(_, n)| n.eq_ignore_ascii_case(a)))
                            .cloned()
                            .or_else(foreground_name)
                    })
                } else {
                    None
                };
                n = n.wrapping_add(1);
                let now = crate::now_ms() as i64;
                let outcome = tracker.tick(now, active, || {
                    super::read_sample(metrics.as_ref(), n.is_multiple_of(TEMP_EVERY))
                });
                state.running.store(tracker.is_running(), Ordering::Relaxed);
                match outcome {
                    Outcome::Finished(Some(s)) => {
                        let s = *s;
                        let _ = crate::focus::with_store(&journal, |st| {
                            st.game_session_add(s.started_ms, s.ended_ms, &s.encode())
                                .map_err(|e| e.to_string())
                        });
                        let _ = app.emit(CHANGED_EVENT, ());
                    }
                    Outcome::Finished(None) => {
                        let _ = app.emit(CHANGED_EVENT, ());
                    }
                    Outcome::Running | Outcome::Idle => {}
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

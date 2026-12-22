//! Relatório de sessão de jogo (Windows e Linux). Desligado por padrão. Só lê o sistema pelos mesmos
//! contadores do painel e do Gerenciador de Tarefas: não desenha nada no jogo, não injeta DLL, não
//! lê a memória de outro processo e não usa driver. O FPS (Windows) vem da captura própria via
//! ETW (`klyn_platform_windows::fps_etw`), e do RTSS só quando essa captura não está disponível.
//! A decisão do que é "jogo ativo" e o resumo ficam em `klyn_core::game_session`; aqui só se
//! amostra e se guarda.

use super::JournalState;
use crate::dto::{GameSessionDto, GameSessionsDto};
use klyn_core::game_session::{likely_bottleneck, SessionSummary};
use klyn_store::Store;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::State;
#[cfg(any(windows, target_os = "linux"))]
use tauri::{Emitter, Manager};

const ENABLED_KEY: &str = "game_report_enabled";

/// Evento para a interface atualizar a lista.
#[cfg(any(windows, target_os = "linux"))]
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

#[cfg(windows)]
fn rtss_detected() -> bool {
    klyn_platform_windows::rtss::is_running()
}

/// Captura própria de FPS via ETW, ligada uma vez e reaproveitada. `None` quando não deu para
/// ligar (sem administrador nem grupo "Performance Log Users"); nesse caso o RTSS continua
/// como alternativa em `read_sample`.
#[cfg(windows)]
fn fps_etw() -> Option<&'static klyn_platform_windows::fps_etw::FpsEtw> {
    static ETW: std::sync::OnceLock<Option<klyn_platform_windows::fps_etw::FpsEtw>> =
        std::sync::OnceLock::new();
    ETW.get_or_init(|| klyn_platform_windows::fps_etw::FpsEtw::start().ok())
        .as_ref()
}

#[cfg(not(windows))]
fn rtss_detected() -> bool {
    false
}

fn view(store: &Store, state: &GameSessionState) -> Result<GameSessionsDto, String> {
    let rows = store.game_sessions_list().map_err(|e| e.to_string())?;
    Ok(GameSessionsDto {
        supported: cfg!(any(windows, target_os = "linux")),
        enabled: enabled(store),
        running: state.running.load(Ordering::Relaxed),
        rtss_detected: rtss_detected(),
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
#[cfg(any(windows, target_os = "linux"))]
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
    // FPS: primeiro a medição própria do Klyn via ETW (eventos de Present do DXGI); se não
    // houver (sem privilégio de administrador, ou o programa ainda não apresentou quadro
    // nenhum), cai para o RTSS, se ele estiver aberto e medindo o mesmo programa.
    #[cfg(windows)]
    {
        let pid = klyn_platform_windows::focus::foreground_process_id();
        s.fps = pid
            .and_then(|p| fps_etw().and_then(|e| e.fps_for(p)))
            .or_else(|| klyn_platform_windows::rtss::foreground_fps(pid));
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

#[cfg(any(windows, target_os = "linux"))]
mod watcher {
    use super::*;
    use klyn_core::focus::wants_focus;
    use klyn_core::game_session::{Outcome, SessionTracker};

    const POLL: std::time::Duration = std::time::Duration::from_secs(5);
    /// A temperatura passa pelo WMI quando não há leitura rápida; por isso só a cada 2 passadas.
    const TEMP_EVERY: u32 = 2;

    /// O que muda por sistema: tela cheia e programa em primeiro plano.
    #[cfg(windows)]
    mod os {
        pub fn fullscreen() -> bool {
            klyn_platform_windows::focus::fullscreen_active()
        }
        pub fn foreground_name(names: &[(u32, String)]) -> Option<String> {
            let pid = klyn_platform_windows::focus::foreground_process_id()?;
            names
                .iter()
                .find(|(p, _)| *p == pid)
                .map(|(_, n)| n.clone())
        }
    }

    /// No Linux só o X11 informa tela cheia e janela ativa (xprop); no Wayland as duas respostas
    /// são "não sei" e a sessão só começa por programa da lista "Apps em foco".
    #[cfg(target_os = "linux")]
    mod os {
        pub fn fullscreen() -> bool {
            klyn_platform_linux::session::fullscreen_active()
        }
        pub fn foreground_name(_: &[(u32, String)]) -> Option<String> {
            klyn_platform_linux::session::active_window_program()
        }
    }

    fn process_names() -> Vec<(u32, String)> {
        crate::platform::process_source()
            .processes()
            .map(|l| l.into_iter().map(|p| (p.pid, p.image_name)).collect())
            .unwrap_or_default()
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
                    let full = os::fullscreen();
                    wants_focus(&views, &cfg, full).then(|| {
                        cfg.focus_apps
                            .iter()
                            .find(|a| names.iter().any(|(_, n)| n.eq_ignore_ascii_case(a)))
                            .cloned()
                            .or_else(|| os::foreground_name(&names))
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

/// Liga o vigia (Windows e Linux). Em outros sistemas não faz nada.
pub fn boot(app: &tauri::AppHandle) {
    #[cfg(any(windows, target_os = "linux"))]
    watcher::spawn(app.clone());
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = app;
}

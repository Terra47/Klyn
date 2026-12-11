//! Modo Foco: aplica e desfaz o que o núcleo (`klyn_core::focus`) decidiu. Só chamadas de usuário
//! do Windows; nunca encerra processo, nunca toca em processo protegido. Cada mudança guarda o
//! valor anterior nas configurações, então a reversão funciona mesmo se o Klyn fechar no meio.

use super::{now_ms, platform, JournalState};
use crate::dto::{FocusActiveDto, FocusConfigDto, FocusDto, FocusSummaryDto};
use klyn_core::focus::{select_secondary, wants_focus, Applied, FocusConfig, ProcView, Session};
use klyn_store::Store;
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};

const SESSION_KEY: &str = "focus_session";
/// Memória baixa: menos de 15% livre ou menos de 2 GiB.
const LOW_PERCENT: f64 = 15.0;
const LOW_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// O passo de memória, quando ainda faltar memória, no máximo a cada 10 minutos.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
const MEMORY_EVERY_MS: u64 = 10 * 60 * 1000;

#[cfg(windows)]
mod os {
    use klyn_platform_windows::focus as f;
    pub fn supported() -> bool {
        true
    }
    pub fn demote(pid: u32) -> Result<u32, String> {
        f::demote_process(pid)
    }
    pub fn restore(pid: u32, prev: u32) -> Result<(), String> {
        f::restore_process(pid, prev)
    }
    pub fn trim(pid: u32) -> Result<(), String> {
        f::trim_working_set(pid)
    }
    pub fn purge() -> Result<(), String> {
        f::purge_standby_list()
    }
    pub fn plan() -> Result<String, String> {
        f::active_power_plan()
    }
    pub fn set_plan(g: &str) -> Result<(), String> {
        f::set_power_plan(g)
    }
    pub fn high_performance() -> &'static str {
        f::HIGH_PERFORMANCE
    }
    pub fn fullscreen() -> bool {
        f::fullscreen_active()
    }
}

/// Linux: o que dá para fazer e desfazer sem privilégio. Prioridade de processos não entra: o
/// kernel não deixa o próprio usuário devolver a prioridade depois de rebaixá-la, e o Klyn só
/// faz o que consegue reverter. Também não existe "limpar a memória".
#[cfg(target_os = "linux")]
mod os {
    use klyn_platform_linux::session as s;
    const NO: &str = "não disponível no Linux";
    pub fn supported() -> bool {
        true
    }
    pub fn demote(_: u32) -> Result<u32, String> {
        Err("o Linux não deixa devolver a prioridade sem privilégio".into())
    }
    pub fn restore(_: u32, _: u32) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn trim(_: u32) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn purge() -> Result<(), String> {
        Err("o Linux gerencia o cache de arquivos sozinho; o Klyn não mexe nele".into())
    }
    pub fn plan() -> Result<String, String> {
        s::power_profile()
    }
    pub fn set_plan(g: &str) -> Result<(), String> {
        s::set_power_profile(g)
    }
    pub fn high_performance() -> &'static str {
        "performance"
    }
    pub fn fullscreen() -> bool {
        s::fullscreen_active()
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod os {
    const NO: &str = "o Modo Foco só existe no Windows e no Linux";
    pub fn supported() -> bool {
        false
    }
    pub fn demote(_: u32) -> Result<u32, String> {
        Err(NO.into())
    }
    pub fn restore(_: u32, _: u32) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn trim(_: u32) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn purge() -> Result<(), String> {
        Err(NO.into())
    }
    pub fn plan() -> Result<String, String> {
        Err(NO.into())
    }
    pub fn set_plan(_: &str) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn high_performance() -> &'static str {
        ""
    }
    #[allow(dead_code)]
    pub fn fullscreen() -> bool {
        false
    }
}

/// Sessão em andamento, com o que o passo de memória fez.
#[derive(Debug, Default)]
pub struct Active {
    session: Session,
    memory_step: String,
    trimmed: u32,
    standby: String,
    freed: Option<f64>,
    last_memory_ms: u64,
    /// Quantas leituras seguidas sem motivo para estar em foco (só vale na sessão automática).
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    idle_ticks: u32,
}

#[derive(Default)]
pub struct FocusState(
    pub Mutex<Option<Active>>,
    pub Mutex<Option<FocusSummaryDto>>,
);

pub fn load_config(store: &Store) -> FocusConfig {
    FocusConfig::from_settings(&|k| store.get_setting(k).ok().flatten())
}

pub fn save_config(store: &Store, cfg: &FocusConfig) -> Result<(), String> {
    for (k, v) in cfg.to_settings() {
        store.set_setting(k, &v).map_err(|e| e.to_string())?;
    }
    Ok(())
}

impl From<&FocusConfig> for FocusConfigDto {
    fn from(c: &FocusConfig) -> Self {
        Self {
            auto: c.auto,
            power_plan: c.power_plan,
            focus_apps: c.focus_apps.clone(),
            secondary_apps: c.secondary_apps.clone(),
        }
    }
}

impl From<FocusConfigDto> for FocusConfig {
    fn from(c: FocusConfigDto) -> Self {
        Self {
            auto: c.auto,
            power_plan: c.power_plan,
            focus_apps: c.focus_apps,
            secondary_apps: c.secondary_apps,
        }
        .sanitized()
    }
}

fn views() -> Vec<ProcView> {
    platform::process_source()
        .processes()
        .map(|list| {
            list.into_iter()
                .map(|p| {
                    let path = match p.path {
                        klyn_platform::model::Access::Available(v) => Some(v),
                        _ => None,
                    };
                    ProcView {
                        pid: p.pid,
                        name: p.image_name,
                        path,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn memory() -> Option<(u64, u64)> {
    platform::memory_detail_source()
        .memory_detail()
        .ok()
        .map(|d| (d.available_bytes, d.physical_total_bytes))
}

fn memory_is_low() -> bool {
    memory().is_some_and(|(avail, total)| {
        total > 0 && (avail < LOW_BYTES || (avail as f64) * 100.0 / (total as f64) < LOW_PERCENT)
    })
}

/// Passo de memória, só com a memória baixa: enxuga o conjunto de trabalho dos programas que acabaram
/// de ir para segundo plano e, se o Windows deixar (administrador), esvazia a lista de espera.
/// Uma vez só; nada de laço agressivo.
fn memory_step(active: &mut Active) {
    if !memory_is_low() {
        active.memory_step = "notNeeded".into();
        return;
    }
    let before = memory().map(|m| m.0);
    let mut trimmed = 0;
    for a in &active.session.applied {
        if os::trim(a.pid).is_ok() {
            trimmed += 1;
        }
    }
    active.trimmed += trimmed;
    match os::purge() {
        Ok(()) => active.standby = "purged".into(),
        Err(e) => active.standby = e,
    }
    std::thread::sleep(std::time::Duration::from_millis(1200));
    if let (Some(b), Some((a, _))) = (before, memory()) {
        active.freed = Some(active.freed.unwrap_or(0.0) + (a as f64 - b as f64));
    }
    active.memory_step = "done".into();
    active.last_memory_ms = now_ms() as u64;
}

fn apply_new(active: &mut Active, cfg: &FocusConfig) -> u32 {
    let policy = platform::policy();
    let procs = views();
    let mut count = 0;
    for p in select_secondary(&procs, cfg, &policy) {
        if active.session.applied.iter().any(|a| a.pid == p.pid) {
            continue;
        }
        if let Ok(prev) = os::demote(p.pid) {
            active.session.applied.push(Applied {
                pid: p.pid,
                name: p.name,
                prev_priority: prev,
            });
            count += 1;
        }
    }
    count
}

pub fn start(store: &Store, state: &FocusState, auto: bool) -> Result<(), String> {
    if !os::supported() {
        return Err("o Modo Foco não existe neste sistema".into());
    }
    let mut guard = state.0.lock().map_err(|_| "estado indisponível")?;
    if guard.is_some() {
        return Ok(());
    }
    let cfg = load_config(store);
    let mut active = Active {
        session: Session {
            started_ms: now_ms() as u64,
            auto,
            ..Session::default()
        },
        standby: "none".into(),
        last_memory_ms: now_ms() as u64,
        ..Active::default()
    };
    if cfg.power_plan {
        if let Ok(prev) = os::plan() {
            if os::set_plan(os::high_performance()).is_ok() {
                active.session.prev_plan = Some(prev);
            }
        }
    }
    apply_new(&mut active, &cfg);
    // Grava antes de seguir: se o Klyn fechar agora, a próxima abertura reverte.
    store
        .set_setting(SESSION_KEY, &active.session.encode())
        .map_err(|e| e.to_string())?;
    memory_step(&mut active);
    *guard = Some(active);
    Ok(())
}

fn restore_all(session: &Session) -> (u32, u32, bool) {
    let live = views();
    let (mut ok, mut bad) = (0, 0);
    for a in &session.applied {
        // O Windows reutiliza PID: só restaura se ainda é o mesmo programa.
        let same = live
            .iter()
            .any(|p| p.pid == a.pid && p.name.eq_ignore_ascii_case(&a.name));
        if same && os::restore(a.pid, a.prev_priority).is_ok() {
            ok += 1;
        } else {
            bad += 1;
        }
    }
    let plan_ok = match &session.prev_plan {
        Some(g) => os::set_plan(g).is_ok(),
        None => false,
    };
    (ok, bad, plan_ok)
}

pub fn stop(store: &Store, state: &FocusState) -> Result<FocusSummaryDto, String> {
    let mut guard = state.0.lock().map_err(|_| "estado indisponível")?;
    let Some(active) = guard.take() else {
        return Err("o Modo Foco não está ligado".into());
    };
    let (restored, not_restored, plan_restored) = restore_all(&active.session);
    let _ = store.set_setting(SESSION_KEY, "");
    let summary = FocusSummaryDto {
        ended_ms: now_ms(),
        auto: active.session.auto,
        adjusted: active.session.applied.len() as u32,
        restored,
        not_restored,
        duration_seconds: (now_ms() as u64).saturating_sub(active.session.started_ms) as f64
            / 1000.0,
        power_plan_restored: plan_restored,
        trimmed: active.trimmed,
        standby: active.standby,
        freed_bytes: active.freed,
    };
    if let Ok(mut last) = state.1.lock() {
        *last = Some(summary.clone());
    }
    Ok(summary)
}

/// Reverte uma sessão que ficou para trás (o Klyn fechou ou travou com o Modo Foco ligado).
pub fn recover(store: &Store) {
    let Some(text) = store.get_setting(SESSION_KEY).ok().flatten() else {
        return;
    };
    if let Some(session) = Session::decode(&text) {
        restore_all(&session);
    }
    let _ = store.set_setting(SESSION_KEY, "");
}

pub fn view(store: &Store, state: &FocusState) -> FocusDto {
    let cfg = load_config(store);
    let active = state.0.lock().ok().and_then(|g| {
        g.as_ref().map(|a| {
            let mut programs: Vec<String> = Vec::new();
            for x in &a.session.applied {
                if !programs.iter().any(|n| n.eq_ignore_ascii_case(&x.name)) {
                    programs.push(x.name.clone());
                }
            }
            FocusActiveDto {
                started_ms: a.session.started_ms as f64,
                auto: a.session.auto,
                process_count: a.session.applied.len() as u32,
                programs,
                power_plan_switched: a.session.prev_plan.is_some(),
                memory_step: if a.memory_step.is_empty() {
                    "notNeeded".into()
                } else {
                    a.memory_step.clone()
                },
                trimmed: a.trimmed,
                standby: a.standby.clone(),
                freed_bytes: a.freed,
            }
        })
    });
    FocusDto {
        supported: os::supported(),
        config: (&cfg).into(),
        active,
        last: state.1.lock().ok().and_then(|g| g.clone()),
    }
}

/// Uma passada do vigia (a cada 5 s). Devolve `true` se o estado mudou, para a interface atualizar.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub fn tick(store: &Store, state: &FocusState) -> bool {
    let cfg = load_config(store);
    let running = state.0.lock().map(|g| g.is_some()).unwrap_or(false);
    if !running {
        if !cfg.auto || !os::supported() {
            return false;
        }
        let want = wants_focus(&views(), &cfg, os::fullscreen());
        return want && start(store, state, true).is_ok();
    }
    // Sessão em andamento: pega programas novos e vê se a automática ainda faz sentido.
    let mut changed = false;
    let mut stop_now = false;
    if let Ok(mut guard) = state.0.lock() {
        if let Some(active) = guard.as_mut() {
            if apply_new(active, &cfg) > 0 {
                let _ = store.set_setting(SESSION_KEY, &active.session.encode());
                changed = true;
            }
            if now_ms() as u64 > active.last_memory_ms + MEMORY_EVERY_MS && memory_is_low() {
                memory_step(active);
                changed = true;
            }
            if active.session.auto {
                if wants_focus(&views(), &cfg, os::fullscreen()) {
                    active.idle_ticks = 0;
                } else {
                    active.idle_ticks += 1;
                    stop_now = active.idle_ticks >= 2;
                }
            }
        }
    }
    if stop_now {
        let _ = stop(store, state);
        return true;
    }
    changed
}

/// Evento para a interface atualizar o botão e o resumo.
pub const CHANGED_EVENT: &str = "klyn-focus-changed";

pub(crate) fn with_store<T>(
    journal: &JournalState,
    f: impl FnOnce(&Store) -> Result<T, String>,
) -> Result<T, String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    f(store)
}

#[tauri::command]
#[specta::specta]
pub async fn focus_get(
    journal: State<'_, JournalState>,
    state: State<'_, FocusState>,
) -> Result<FocusDto, String> {
    with_store(&journal, |s| Ok(view(s, &state)))
}

#[tauri::command]
#[specta::specta]
pub async fn focus_set_config(
    input: FocusConfigDto,
    journal: State<'_, JournalState>,
    state: State<'_, FocusState>,
) -> Result<FocusDto, String> {
    let cfg: FocusConfig = input.into();
    with_store(&journal, |s| {
        save_config(s, &cfg)?;
        Ok(view(s, &state))
    })
}

#[tauri::command]
#[specta::specta]
pub async fn focus_start(
    app: tauri::AppHandle,
    journal: State<'_, JournalState>,
    state: State<'_, FocusState>,
) -> Result<FocusDto, String> {
    let r = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || {
            let journal = app.state::<JournalState>();
            let state = app.state::<FocusState>();
            with_store(&journal, |s| {
                start(s, &state, false)?;
                Ok(view(s, &state))
            })
        }
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = (&journal, &state);
    let _ = app.emit(CHANGED_EVENT, ());
    Ok(r)
}

#[tauri::command]
#[specta::specta]
pub async fn focus_stop(app: tauri::AppHandle) -> Result<FocusSummaryDto, String> {
    let r = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || {
            let journal = app.state::<JournalState>();
            let state = app.state::<FocusState>();
            with_store(&journal, |s| stop(s, &state))
        }
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit(CHANGED_EVENT, ());
    Ok(r)
}

/// Ao sair do Klyn com o Modo Foco ligado, desfaz tudo antes.
pub fn shutdown(app: &tauri::AppHandle) {
    let journal = app.state::<JournalState>();
    let state = app.state::<FocusState>();
    let _ = with_store(&journal, |s| stop(s, &state).map(|_| ()));
}

/// Na abertura: desfaz o que uma sessão anterior deixou e liga o vigia da sessão automática.
pub fn boot(app: &tauri::AppHandle) {
    {
        let journal = app.state::<JournalState>();
        let _ = with_store(&journal, |s| {
            recover(s);
            Ok(())
        });
    }
    #[cfg(any(windows, target_os = "linux"))]
    {
        let app = app.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let changed = {
                let journal = app.state::<JournalState>();
                let state = app.state::<FocusState>();
                with_store(&journal, |s| Ok(tick(s, &state))).unwrap_or(false)
            };
            if changed {
                let _ = app.emit(CHANGED_EVENT, ());
            }
        });
    }
}

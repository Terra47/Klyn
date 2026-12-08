//! Ações do menu de um processo no Desempenho: Modo de Eficiência, congelar/retomar e abrir o
//! local do arquivo. Tudo em modo usuário. Antes de qualquer ação o núcleo confere, pela política,
//! que o processo não é protegido e que o PID continua sendo do mesmo programa.

use crate::dto::ProcessDto;
use crate::platform;
use crate::JournalState;
use serde::Deserialize;
use specta::Type;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

/// Chave onde ficam os processos congelados (para retomar se o Klyn fechar sem retomar).
const FROZEN_KEY: &str = "frozen_processes";
/// Prioridade "normal" do Windows, usada ao desligar o Modo de Eficiência de um processo que o
/// Klyn não rebaixou (o valor anterior é desconhecido).
#[cfg_attr(not(windows), allow(dead_code))]
const NORMAL_PRIORITY: u32 = 0x20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ProcessActionKind {
    EfficiencyOn,
    EfficiencyOff,
    Freeze,
    Resume,
    OpenLocation,
}

#[derive(Default)]
struct Inner {
    /// PID -> (nome, prioridade anterior) dos processos que o Klyn pôs em Modo de Eficiência.
    efficiency: HashMap<u32, (String, u32)>,
    /// PID -> nome dos processos que o Klyn congelou.
    frozen: HashMap<u32, String>,
}

#[derive(Default)]
pub struct ProcActions(Mutex<Inner>);

impl ProcActions {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Marca na lista quais processos estão congelados ou em Modo de Eficiência por ação do Klyn.
    pub fn mark(&self, rows: &mut [ProcessDto]) {
        let g = self.lock();
        for p in rows {
            p.frozen = g
                .frozen
                .get(&p.pid)
                .is_some_and(|n| n.eq_ignore_ascii_case(&p.name));
            p.efficiency = g
                .efficiency
                .get(&p.pid)
                .is_some_and(|(n, _)| n.eq_ignore_ascii_case(&p.name));
        }
    }
}

#[cfg(windows)]
mod os {
    use klyn_platform_windows::{focus as f, procctl as c};
    pub fn demote(pid: u32) -> Result<u32, String> {
        f::demote_process(pid)
    }
    pub fn restore(pid: u32, prev: u32) -> Result<(), String> {
        f::restore_process(pid, prev)
    }
    pub fn suspend(pid: u32) -> Result<u32, String> {
        c::suspend_process(pid)
    }
    pub fn resume(pid: u32) -> Result<u32, String> {
        c::resume_process(pid)
    }
    pub fn reveal(path: &str) -> Result<(), String> {
        c::reveal_in_explorer(path)
    }
}

#[cfg(not(windows))]
mod os {
    const NO: &str = "Unsupported";
    pub fn demote(_: u32) -> Result<u32, String> {
        Err(NO.into())
    }
    pub fn restore(_: u32, _: u32) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn suspend(_: u32) -> Result<u32, String> {
        Err(NO.into())
    }
    pub fn resume(_: u32) -> Result<u32, String> {
        Err(NO.into())
    }
    pub fn reveal(_: &str) -> Result<(), String> {
        Err(NO.into())
    }
}

fn encode(frozen: &HashMap<u32, String>) -> String {
    frozen
        .iter()
        .map(|(pid, name)| format!("{pid}:{name}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn decode(text: &str) -> Vec<(u32, String)> {
    text.lines()
        .filter_map(|l| {
            let (pid, name) = l.split_once(':')?;
            Some((pid.parse().ok()?, name.to_owned()))
        })
        .collect()
}

fn persist(app_journal: &JournalState, frozen: &HashMap<u32, String>) {
    let text = encode(frozen);
    let _ = crate::focus::with_store(app_journal, |s| {
        s.set_setting(FROZEN_KEY, &text).map_err(|e| e.to_string())
    });
}

/// Resultado da checagem de segurança: o processo vivo, já conferido.
struct Checked {
    path: Option<String>,
}

/// Procura o PID na lista de agora, confere o nome e pergunta à política. Os códigos de erro são
/// estáveis (a interface os traduz): `Changed`, `Protected`.
fn check(pid: u32, name: &str) -> Result<Checked, String> {
    let list = platform::process_source()
        .processes()
        .map_err(|e| e.to_string())?;
    let live = list
        .into_iter()
        .map(ProcessDto::from)
        .find(|p| p.pid == pid)
        .ok_or("Changed")?;
    if !live.name.eq_ignore_ascii_case(name) {
        return Err("Changed".into());
    }
    if platform::policy().is_protected_process(pid, &live.name, live.path.as_deref()) {
        return Err("Protected".into());
    }
    Ok(Checked { path: live.path })
}

fn run(
    acts: &ProcActions,
    journal: &JournalState,
    pid: u32,
    name: &str,
    action: ProcessActionKind,
    confirmed: bool,
) -> Result<(), String> {
    let checked = check(pid, name)?;
    match action {
        ProcessActionKind::OpenLocation => {
            let path = checked.path.ok_or("Changed")?;
            os::reveal(&path)
        }
        ProcessActionKind::EfficiencyOn => {
            let prev = os::demote(pid)?;
            acts.lock().efficiency.insert(pid, (name.to_owned(), prev));
            Ok(())
        }
        ProcessActionKind::EfficiencyOff => {
            let prev = acts
                .lock()
                .efficiency
                .get(&pid)
                .map_or(NORMAL_PRIORITY, |(_, p)| *p);
            os::restore(pid, prev)?;
            acts.lock().efficiency.remove(&pid);
            Ok(())
        }
        ProcessActionKind::Freeze => {
            if !confirmed {
                return Err("NeedsConfirmation".into());
            }
            // Registra antes de congelar: se o Klyn fechar no meio, a retomada na abertura já sabe.
            let snapshot = {
                let mut g = acts.lock();
                g.frozen.insert(pid, name.to_owned());
                g.frozen.clone()
            };
            persist(journal, &snapshot);
            if let Err(e) = os::suspend(pid) {
                let snapshot = {
                    let mut g = acts.lock();
                    g.frozen.remove(&pid);
                    g.frozen.clone()
                };
                persist(journal, &snapshot);
                return Err(e);
            }
            Ok(())
        }
        ProcessActionKind::Resume => {
            os::resume(pid)?;
            let snapshot = {
                let mut g = acts.lock();
                g.frozen.remove(&pid);
                g.frozen.clone()
            };
            persist(journal, &snapshot);
            Ok(())
        }
    }
}

/// Executa uma ação do menu. `confirmed` só vale para congelar (a interface mostra a confirmação).
#[tauri::command]
#[specta::specta]
pub async fn process_action(
    pid: u32,
    name: String,
    action: ProcessActionKind,
    confirmed: bool,
    acts: State<'_, ProcActions>,
    journal: State<'_, JournalState>,
) -> Result<(), String> {
    run(&acts, &journal, pid, &name, action, confirmed)
}

/// Retoma tudo o que o Klyn congelou (ao sair e, se o Klyn caiu, na abertura seguinte).
fn resume_all(acts: &ProcActions, journal: &JournalState) {
    let pids: Vec<u32> = acts.lock().frozen.keys().copied().collect();
    for pid in pids {
        let _ = os::resume(pid);
    }
    acts.lock().frozen.clear();
    persist(journal, &HashMap::new());
}

pub fn shutdown(app: &AppHandle) {
    resume_all(&app.state::<ProcActions>(), &app.state::<JournalState>());
}

/// Na abertura: retoma o que uma execução anterior deixou congelado (só se o PID ainda for do
/// mesmo programa).
pub fn boot(app: &AppHandle) {
    let journal = app.state::<JournalState>();
    let text = crate::focus::with_store(&journal, |s| {
        s.get_setting(FROZEN_KEY).map_err(|e| e.to_string())
    })
    .ok()
    .flatten()
    .unwrap_or_default();
    if text.is_empty() {
        return;
    }
    let live = platform::process_source().processes().unwrap_or_default();
    for (pid, name) in decode(&text) {
        let same = live
            .iter()
            .any(|p| p.pid == pid && p.image_name.eq_ignore_ascii_case(&name));
        if same {
            let _ = os::resume(pid);
        }
    }
    persist(&journal, &HashMap::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_list_survives_encoding() {
        let mut m = HashMap::new();
        m.insert(42, "meu app.exe".to_owned());
        let back = decode(&encode(&m));
        assert_eq!(back, vec![(42, "meu app.exe".to_owned())]);
        assert!(decode("lixo\n:x\nabc:y").is_empty());
    }
}

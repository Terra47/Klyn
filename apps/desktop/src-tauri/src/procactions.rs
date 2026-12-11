//! Ações do menu de um processo no Desempenho: Modo de Eficiência, congelar/retomar e abrir o
//! local do arquivo. Tudo em modo usuário. Antes de qualquer ação o núcleo confere, pela política,
//! que o processo não é protegido e que o PID continua sendo do mesmo programa.

use crate::dto::ProcessDto;
use crate::platform;
use crate::JournalState;
use serde::{Deserialize, Serialize};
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
    pub fn trim(pid: u32) -> Result<(), String> {
        f::trim_working_set(pid)
    }
}

#[cfg(target_os = "linux")]
mod os {
    use klyn_platform_linux::session as s;
    const NO: &str = "não disponível no Linux";
    pub fn demote(_: u32) -> Result<u32, String> {
        Err("o Linux não deixa devolver a prioridade sem privilégio".into())
    }
    pub fn restore(_: u32, _: u32) -> Result<(), String> {
        Err(NO.into())
    }
    pub fn suspend(pid: u32) -> Result<u32, String> {
        let name = comm(pid)?;
        s::signal_process(pid, &name, true).map(|()| 0)
    }
    pub fn resume(pid: u32) -> Result<u32, String> {
        let name = comm(pid)?;
        s::signal_process(pid, &name, false).map(|()| 0)
    }
    pub fn reveal(path: &str) -> Result<(), String> {
        s::reveal_in_file_manager(path)
    }
    pub fn trim(_: u32) -> Result<(), String> {
        Err(NO.into())
    }
    fn comm(pid: u32) -> Result<String, String> {
        std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .map(|c| c.trim().to_owned())
            .map_err(|_| "o processo não existe mais".to_owned())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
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
    pub fn trim(_: u32) -> Result<(), String> {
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

/// Um app da lista "secundários" do Modo Foco que está aberto e pode ter o conjunto de trabalho reduzido.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TrimCandidateDto {
    pub pid: u32,
    pub name: String,
    /// Memória residente (working set) agora, em bytes.
    pub working_set_bytes: f64,
}

/// O que aconteceu com um app na redução de conjunto de trabalho.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TrimItemDto {
    pub pid: u32,
    pub name: String,
    /// `trimmed` ou `failed`.
    pub status: String,
    pub before_bytes: Option<f64>,
    pub after_bytes: Option<f64>,
    /// Motivo da falha (código estável ou texto do sistema).
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TrimResultDto {
    pub items: Vec<TrimItemDto>,
    /// Soma, só dos que foram reduzidos, de (antes - depois) da memória residente medida.
    pub reduced_bytes: f64,
}

/// Apps vivos que estão na lista de secundários do Modo Foco e não são protegidos.
fn trim_candidates(journal: &JournalState) -> Result<Vec<TrimCandidateDto>, String> {
    let cfg = crate::focus::with_store(journal, |s| Ok(crate::focus::load_config(s)))?;
    let wanted: std::collections::HashSet<String> = cfg
        .secondary_apps
        .iter()
        .map(|n| n.to_lowercase())
        .collect();
    let policy = platform::policy();
    let list = platform::process_source()
        .processes()
        .map_err(|e| e.to_string())?;
    let mut out: Vec<TrimCandidateDto> = list
        .into_iter()
        .map(ProcessDto::from)
        .filter(|p| wanted.contains(&p.name.to_lowercase()))
        .filter(|p| !policy.is_protected_process(p.pid, &p.name, p.path.as_deref()))
        .filter_map(|p| {
            Some(TrimCandidateDto {
                pid: p.pid,
                name: p.name,
                working_set_bytes: p.working_set_bytes?,
            })
        })
        .collect();
    out.sort_by(|a, b| b.working_set_bytes.total_cmp(&a.working_set_bytes));
    Ok(out)
}

/// Apps secundários abertos agora. Só leitura.
#[tauri::command]
#[specta::specta]
pub async fn trim_review(
    journal: State<'_, JournalState>,
) -> Result<Vec<TrimCandidateDto>, String> {
    trim_candidates(&journal)
}

/// Pede ao Windows que reduza o conjunto de trabalho dos apps marcados. Só atua em PIDs que a lista
/// refeita agora ainda mostra (mesmo programa, da lista de secundários, não protegido). Mede antes e
/// depois; não encerra nada, e o app volta a ocupar memória se precisar das páginas.
#[tauri::command]
#[specta::specta]
pub async fn trim_apply(
    pids: Vec<u32>,
    journal: State<'_, JournalState>,
) -> Result<TrimResultDto, String> {
    let current = trim_candidates(&journal)?;
    let mut items = Vec::new();
    for pid in pids {
        let Some(c) = current.iter().find(|c| c.pid == pid) else {
            items.push(TrimItemDto {
                pid,
                name: String::new(),
                status: "failed".into(),
                before_bytes: None,
                after_bytes: None,
                detail: Some("Changed".into()),
            });
            continue;
        };
        let item = match os::trim(pid) {
            Ok(()) => {
                std::thread::sleep(std::time::Duration::from_millis(300));
                let after = platform::process_source()
                    .processes()
                    .ok()
                    .and_then(|l| l.into_iter().find(|p| p.pid == pid))
                    .map(ProcessDto::from)
                    .and_then(|p| p.working_set_bytes);
                TrimItemDto {
                    pid,
                    name: c.name.clone(),
                    status: "trimmed".into(),
                    before_bytes: Some(c.working_set_bytes),
                    after_bytes: after,
                    detail: None,
                }
            }
            Err(e) => TrimItemDto {
                pid,
                name: c.name.clone(),
                status: "failed".into(),
                before_bytes: Some(c.working_set_bytes),
                after_bytes: None,
                detail: Some(e),
            },
        };
        items.push(item);
    }
    let reduced_bytes = items
        .iter()
        .filter(|i| i.status == "trimmed")
        .filter_map(|i| Some((i.before_bytes? - i.after_bytes?).max(0.0)))
        .sum();
    Ok(TrimResultDto {
        items,
        reduced_bytes,
    })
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

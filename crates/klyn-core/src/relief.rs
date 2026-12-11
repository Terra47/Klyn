//! Sugestões para "Liberar memória": programas em segundo plano que o Windows costuma reabrir
//! sozinhos e que, neste instante, não têm nenhuma janela aberta.
//!
//! Regras (todas puras e testadas, sem acesso ao sistema):
//! - só entra quem está numa lista curta e conhecida de componentes dispensáveis (Xbox, Widgets,
//!   Phone Link, Skype antigo, Edge em segundo plano). Nada fora dessa lista é sugerido;
//! - nunca um processo protegido pela política, nem sem caminho conhecido;
//! - nunca um programa com janela visível, nem qualquer processo do Edge se algum processo dele
//!   tem janela (a pessoa usa o navegador agora);
//! - a decisão final é do usuário: aqui só nasce a lista, nada é encerrado.

use crate::policy::{Policy, Verdict};
use std::collections::HashSet;

/// Um processo como a regra o enxerga.
#[derive(Debug, Clone)]
pub struct ProcView {
    pub pid: u32,
    pub name: String,
    pub path: Option<String>,
    /// Memória privada (a que só o processo usa), em bytes, quando o sistema informa.
    pub private_bytes: Option<u64>,
}

/// Por que o item foi sugerido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Componente Xbox sem janela aberta.
    XboxBackground,
    /// Widgets do Windows sem janela aberta.
    WidgetsBackground,
    /// Phone Link sem janela aberta.
    PhoneLinkBackground,
    /// Skype antigo sem janela aberta.
    SkypeBackground,
    /// Microsoft Edge só em segundo plano (nenhuma janela dele está aberta).
    EdgeBackground,
    /// Indexador de arquivos da área de trabalho (Tracker, LocalSearch ou Baloo), sem janela.
    FileIndexer,
}

impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Reason::XboxBackground => "xbox",
            Reason::WidgetsBackground => "widgets",
            Reason::PhoneLinkBackground => "phoneLink",
            Reason::SkypeBackground => "skype",
            Reason::EdgeBackground => "edge",
            Reason::FileIndexer => "indexer",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub pid: u32,
    pub name: String,
    pub path: String,
    pub private_bytes: Option<u64>,
    pub reason: Reason,
}

fn norm(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

fn base(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// Caminho (já normalizado) de um processo do Edge instalado na pasta padrão.
fn is_edge(path: &str) -> bool {
    base(path) == "msedge.exe" && path.contains("\\microsoft\\edge\\application\\")
}

/// Indexadores de arquivos que o ambiente gráfico (GNOME ou KDE) reinicia sozinho quando precisa.
const LINUX_INDEXERS: &[&str] = &[
    "tracker-miner-fs-3",
    "tracker-extract-3",
    "localsearch-3",
    "localsearch-extractor-3",
    "baloo_file",
    "baloo_file_extractor",
];

fn is_linux_indexer(path: &str) -> bool {
    // `norm` troca `/` por `\`: caminhos do Linux começam por `\usr\`.
    path.starts_with("\\usr\\") && LINUX_INDEXERS.contains(&base(path))
}

fn classify(path: &str) -> Option<Reason> {
    let name = base(path);
    if is_linux_indexer(path) {
        return Some(Reason::FileIndexer);
    }
    if is_edge(path) {
        return Some(Reason::EdgeBackground);
    }
    // Só apps da loja da Microsoft, na pasta WindowsApps.
    let apps = "\\windowsapps\\";
    let (_, tail) = path.split_once(apps)?;
    let pkg = tail.split('\\').next().unwrap_or("");
    // A barra de jogos grava e captura tela: nunca é sugerida.
    if name.starts_with("gamebar") {
        return None;
    }
    if pkg.starts_with("microsoft.xbox")
        || pkg.starts_with("microsoft.gamingapp")
        || pkg.starts_with("microsoft.gamingservices")
    {
        return Some(Reason::XboxBackground);
    }
    if pkg.starts_with("microsoftwindows.client.webexperience") {
        return Some(Reason::WidgetsBackground);
    }
    if pkg.starts_with("microsoft.yourphone") || pkg.starts_with("microsoft.windowsphone") {
        return Some(Reason::PhoneLinkBackground);
    }
    if pkg.starts_with("microsoft.skypeapp") {
        return Some(Reason::SkypeBackground);
    }
    None
}

/// Candidatos agora. `windowed` são os PIDs com janela visível neste instante.
/// Ordena pelo que mais libera.
pub fn suggest(procs: &[ProcView], windowed: &HashSet<u32>, policy: &Policy) -> Vec<Candidate> {
    // Se qualquer processo do Edge tem janela, a pessoa está usando o navegador: nenhum entra.
    let edge_in_use = procs.iter().any(|p| {
        p.path
            .as_deref()
            .is_some_and(|path| is_edge(&norm(path)) && windowed.contains(&p.pid))
    });
    let mut out: Vec<Candidate> = procs
        .iter()
        .filter_map(|p| {
            let path = p.path.as_deref()?;
            if windowed.contains(&p.pid) {
                return None;
            }
            let normalized = norm(path);
            // Os indexadores ficam em /usr/libexec, pasta protegida em bloco pela política; só
            // eles (nome exato) escapam disso, e ainda passam pela regra de processos críticos.
            let protected = if is_linux_indexer(&normalized) {
                matches!(policy.check_process(p.pid, &p.name), Verdict::Deny(_))
            } else {
                policy.is_protected_process(p.pid, &p.name, Some(path))
            };
            if protected {
                return None;
            }
            let reason = classify(&normalized)?;
            if reason == Reason::EdgeBackground && edge_in_use {
                return None;
            }
            Some(Candidate {
                pid: p.pid,
                name: p.name.clone(),
                path: path.to_owned(),
                private_bytes: p.private_bytes,
                reason,
            })
        })
        .collect();
    out.sort_by_key(|c| std::cmp::Reverse(c.private_bytes.unwrap_or(0)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::PolicyContext;

    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "ana".into(),
            own_pid: 1,
        })
    }

    fn p(pid: u32, name: &str, path: &str, mb: u64) -> ProcView {
        ProcView {
            pid,
            name: name.into(),
            path: Some(path.into()),
            private_bytes: Some(mb * 1024 * 1024),
        }
    }

    const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
    const XBOX: &str =
        r"C:\Program Files\WindowsApps\Microsoft.GamingApp_2.1_x64__8wekyb3d8bbwe\XboxPcApp.exe";

    #[test]
    fn linux_file_indexers_are_suggested_only_from_usr() {
        let procs = [
            p(
                40,
                "tracker-miner-fs-3",
                "/usr/libexec/tracker-miner-fs-3",
                150,
            ),
            p(41, "baloo_file", "/usr/bin/baloo_file", 60),
            p(42, "tracker-miner-fs-3", "/home/ana/tracker-miner-fs-3", 60),
            p(43, "firefox", "/usr/lib/firefox/firefox", 900),
        ];
        let out = suggest(&procs, &HashSet::new(), &policy());
        let pids: Vec<u32> = out.iter().map(|c| c.pid).collect();
        assert_eq!(pids, vec![40, 41]);
        assert!(out.iter().all(|c| c.reason == Reason::FileIndexer));
    }

    #[test]
    fn edge_in_background_is_suggested() {
        let procs = [
            p(10, "msedge.exe", EDGE, 120),
            p(11, "msedge.exe", EDGE, 80),
        ];
        let out = suggest(&procs, &HashSet::new(), &policy());
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|c| c.reason == Reason::EdgeBackground));
        assert_eq!(out[0].pid, 10, "ordena pelo que mais libera");
    }

    #[test]
    fn edge_with_any_visible_window_is_never_suggested() {
        let procs = [
            p(10, "msedge.exe", EDGE, 300),
            p(11, "msedge.exe", EDGE, 80),
        ];
        let windowed = HashSet::from([11]);
        assert!(suggest(&procs, &windowed, &policy()).is_empty());
    }

    #[test]
    fn xbox_without_window_is_suggested_and_with_window_is_not() {
        let procs = [p(20, "XboxPcApp.exe", XBOX, 90)];
        let out = suggest(&procs, &HashSet::new(), &policy());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].reason, Reason::XboxBackground);
        assert!(suggest(&procs, &HashSet::from([20]), &policy()).is_empty());
    }

    #[test]
    fn unknown_programs_are_never_suggested() {
        let procs = [
            p(
                30,
                "chrome.exe",
                r"C:\Program Files\Google\Chrome\Application\chrome.exe",
                500,
            ),
            p(31, "game.exe", r"C:\Games\game.exe", 4000),
            p(
                32,
                "obs64.exe",
                r"C:\Program Files\obs-studio\bin\64bit\obs64.exe",
                300,
            ),
        ];
        assert!(suggest(&procs, &HashSet::new(), &policy()).is_empty());
    }

    #[test]
    fn protected_and_unknown_path_are_never_suggested() {
        let procs = [
            p(40, "msedge.exe", r"C:\Windows\System32\msedge.exe", 50),
            ProcView {
                pid: 41,
                name: "XboxPcApp.exe".into(),
                path: None,
                private_bytes: Some(1),
            },
        ];
        assert!(suggest(&procs, &HashSet::new(), &policy()).is_empty());
    }

    #[test]
    fn game_bar_recording_components_are_never_suggested() {
        let procs = [p(
            50,
            "GameBarFTServer.exe",
            r"C:\Program Files\WindowsApps\Microsoft.XboxGamingOverlay_7.0_x64__8wekyb3d8bbwe\GameBarFTServer.exe",
            40,
        )];
        assert!(suggest(&procs, &HashSet::new(), &policy()).is_empty());
    }

    #[test]
    fn edge_lookalike_outside_standard_folder_is_ignored() {
        let procs = [p(
            60,
            "msedge.exe",
            r"C:\Users\ana\Downloads\msedge.exe",
            50,
        )];
        assert!(suggest(&procs, &HashSet::new(), &policy()).is_empty());
    }
}

//! Modo Foco: regras puras (listas, seleção de processos, estado da sessão). Nada aqui toca o
//! sistema. Quem aplica é o shell, com as chamadas de usuário do Windows (prioridade, EcoQoS,
//! plano de energia), sempre revertendo ao desligar. Nunca encerra processo.

use crate::policy::Policy;

/// Apps secundários de fábrica: navegadores, launchers e apps de chat/mídia. A pessoa edita a lista.
pub const DEFAULT_SECONDARY: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "discord.exe",
    "spotify.exe",
    "steam.exe",
    "epicgameslauncher.exe",
    "battle.net.exe",
    "teams.exe",
    "slack.exe",
];

const MAX_NAMES: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusConfig {
    /// Liga e desliga sozinho ao detectar app em foco ou tela cheia.
    pub auto: bool,
    /// Troca para o plano de alto desempenho durante a sessão (e devolve o anterior).
    pub power_plan: bool,
    /// Nomes de executável que, abertos, indicam sessão de foco (ex.: um jogo).
    pub focus_apps: Vec<String>,
    /// Nomes de executável que ficam em segundo plano durante a sessão.
    pub secondary_apps: Vec<String>,
}

impl Default for FocusConfig {
    fn default() -> Self {
        Self {
            auto: false,
            power_plan: false,
            focus_apps: Vec::new(),
            secondary_apps: DEFAULT_SECONDARY.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

/// Aceita só nomes simples de executável (`algo.exe`), em minúsculas, sem pasta nem curingas.
pub fn clean_name(raw: &str) -> Option<String> {
    let n = raw.trim().to_lowercase();
    let ok = n.len() > 4
        && n.len() <= 64
        && n.ends_with(".exe")
        && !n.contains([
            '\\', '/', ':', '*', '?', '"', '<', '>', '|', ',', '\n', '\r',
        ])
        && !n.contains("..");
    ok.then_some(n)
}

fn clean_list(list: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in list.iter().filter_map(|n| clean_name(n)) {
        if !out.contains(&n) && out.len() < MAX_NAMES {
            out.push(n);
        }
    }
    out
}

impl FocusConfig {
    pub fn sanitized(mut self) -> Self {
        self.focus_apps = clean_list(self.focus_apps);
        self.secondary_apps = clean_list(self.secondary_apps);
        // Quem é app em foco nunca é rebaixado.
        let focus = self.focus_apps.clone();
        self.secondary_apps.retain(|n| !focus.contains(n));
        self
    }

    pub fn to_settings(&self) -> Vec<(&'static str, String)> {
        vec![
            ("focus_auto", flag(self.auto)),
            ("focus_power_plan", flag(self.power_plan)),
            ("focus_apps", self.focus_apps.join(",")),
            ("focus_secondary", self.secondary_apps.join(",")),
        ]
    }

    pub fn from_settings(get: &dyn Fn(&str) -> Option<String>) -> Self {
        let d = Self::default();
        let list = |k: &str| {
            get(k).map(|v| {
                v.split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
        };
        Self {
            auto: get("focus_auto").as_deref() == Some("1"),
            power_plan: get("focus_power_plan").as_deref() == Some("1"),
            focus_apps: list("focus_apps").unwrap_or(d.focus_apps),
            secondary_apps: list("focus_secondary").unwrap_or(d.secondary_apps),
        }
        .sanitized()
    }
}

fn flag(b: bool) -> String {
    if b { "1" } else { "0" }.to_owned()
}

/// Vista mínima de um processo para decidir o que rebaixar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcView {
    pub pid: u32,
    pub name: String,
    pub path: Option<String>,
}

fn same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Processos que vão para segundo plano: os da lista de secundários, exceto protegidos pela
/// política (sistema, Defender, Explorer, o próprio Klyn, sem caminho conhecido) e os apps em foco.
pub fn select_secondary(procs: &[ProcView], cfg: &FocusConfig, policy: &Policy) -> Vec<ProcView> {
    procs
        .iter()
        .filter(|p| cfg.secondary_apps.iter().any(|n| same_name(n, &p.name)))
        .filter(|p| !cfg.focus_apps.iter().any(|n| same_name(n, &p.name)))
        .filter(|p| !policy.is_protected_process(p.pid, &p.name, p.path.as_deref()))
        .cloned()
        .collect()
}

/// A sessão automática deve estar ligada agora? Um app em foco aberto ou tela cheia exclusiva.
pub fn wants_focus(procs: &[ProcView], cfg: &FocusConfig, fullscreen: bool) -> bool {
    fullscreen
        || procs
            .iter()
            .any(|p| cfg.focus_apps.iter().any(|n| same_name(n, &p.name)))
}

/// Um processo ajustado: guarda a prioridade anterior para devolver depois.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub pid: u32,
    pub name: String,
    pub prev_priority: u32,
}

/// O que foi mudado na sessão. É gravado nas configurações para a reversão funcionar mesmo se o
/// Klyn fechar no meio.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Session {
    pub started_ms: u64,
    pub auto: bool,
    pub applied: Vec<Applied>,
    /// GUID do plano de energia de antes, se o Klyn o trocou.
    pub prev_plan: Option<String>,
}

impl Session {
    pub fn encode(&self) -> String {
        let mut s = format!(
            "{}\n{}\n{}\n",
            self.started_ms,
            u8::from(self.auto),
            self.prev_plan.as_deref().unwrap_or("")
        );
        for a in &self.applied {
            s.push_str(&format!("{}|{}|{}\n", a.pid, a.prev_priority, a.name));
        }
        s
    }

    pub fn decode(text: &str) -> Option<Self> {
        let mut l = text.lines();
        let started_ms = l.next()?.parse().ok()?;
        let auto = l.next()? == "1";
        let plan = l.next()?;
        let prev_plan = (!plan.is_empty()).then(|| plan.to_owned());
        let applied = l
            .filter_map(|line| {
                let mut p = line.splitn(3, '|');
                Some(Applied {
                    pid: p.next()?.parse().ok()?,
                    prev_priority: p.next()?.parse().ok()?,
                    name: p.next()?.to_owned(),
                })
            })
            .collect();
        Some(Self {
            started_ms,
            auto,
            applied,
            prev_plan,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::PolicyContext;

    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "Ana".into(),
            own_pid: 4242,
        })
    }
    fn p(pid: u32, name: &str, path: Option<&str>) -> ProcView {
        ProcView {
            pid,
            name: name.into(),
            path: path.map(str::to_owned),
        }
    }

    #[test]
    fn names_are_plain_lowercase_exe_only() {
        assert_eq!(clean_name(" Chrome.EXE "), Some("chrome.exe".into()));
        for bad in [
            "",
            ".exe",
            "C:\\x\\a.exe",
            "a/b.exe",
            "*.exe",
            "chrome",
            "..exe",
            "a|b.exe",
        ] {
            assert_eq!(clean_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn focus_apps_are_never_secondary_and_lists_dedupe() {
        let c = FocusConfig {
            focus_apps: vec!["game.exe".into(), "GAME.exe".into()],
            secondary_apps: vec!["game.exe".into(), "chrome.exe".into(), "chrome.exe".into()],
            ..FocusConfig::default()
        }
        .sanitized();
        assert_eq!(c.focus_apps, vec!["game.exe"]);
        assert_eq!(c.secondary_apps, vec!["chrome.exe"]);
    }

    #[test]
    fn settings_round_trip_and_defaults_are_off() {
        let d = FocusConfig::from_settings(&|_| None);
        assert!(!d.auto && !d.power_plan);
        assert_eq!(d.secondary_apps.len(), DEFAULT_SECONDARY.len());
        let c = FocusConfig {
            auto: true,
            power_plan: true,
            focus_apps: vec!["game.exe".into()],
            secondary_apps: vec!["chrome.exe".into()],
        };
        let m: std::collections::HashMap<_, _> = c.to_settings().into_iter().collect();
        assert_eq!(FocusConfig::from_settings(&|k| m.get(k).cloned()), c);
    }

    #[test]
    fn selection_skips_protected_unknown_path_own_and_focus_apps() {
        let cfg = FocusConfig {
            focus_apps: vec!["game.exe".into()],
            secondary_apps: vec![
                "chrome.exe".into(),
                "explorer.exe".into(),
                "klyn.exe".into(),
            ],
            ..FocusConfig::default()
        };
        let procs = [
            p(10, "chrome.exe", Some(r"C:\Apps\chrome.exe")),
            p(11, "chrome.exe", None),
            p(12, "explorer.exe", Some(r"C:\Apps\explorer.exe")),
            p(4242, "klyn.exe", Some(r"C:\Apps\klyn.exe")),
            p(13, "game.exe", Some(r"C:\Apps\game.exe")),
        ];
        let got: Vec<u32> = select_secondary(&procs, &cfg, &policy())
            .iter()
            .map(|x| x.pid)
            .collect();
        assert_eq!(got, vec![10]);
    }

    #[test]
    fn auto_wants_focus_on_focus_app_or_fullscreen() {
        let cfg = FocusConfig {
            focus_apps: vec!["game.exe".into()],
            ..FocusConfig::default()
        };
        assert!(!wants_focus(&[p(1, "a.exe", None)], &cfg, false));
        assert!(wants_focus(&[p(1, "GAME.exe", None)], &cfg, false));
        assert!(wants_focus(&[], &cfg, true));
    }

    #[test]
    fn session_round_trips() {
        let s = Session {
            started_ms: 5,
            auto: true,
            applied: vec![Applied {
                pid: 10,
                name: "chrome.exe".into(),
                prev_priority: 32,
            }],
            prev_plan: Some("381b4222-f694-41f0-9685-ff5bb260df2e".into()),
        };
        assert_eq!(Session::decode(&s.encode()), Some(s));
        assert_eq!(Session::decode("lixo"), None);
    }
}

//! Limpeza automática: o que a pessoa programou, a lista de pastas permitidas e o relatório da
//! última execução. Desligada por padrão. O núcleo só descreve e valida; quem executa é o shell,
//! sempre pelos mesmos caminhos da limpeza manual (política de caminhos e quarentena).

/// Pastas que a limpeza automática pode tocar: só as de menor risco, nunca as que exigem
/// administrador. Qualquer outra categoria é ignorada, mesmo que apareça nas configurações.
pub const ALLOWED_CATEGORIES: &[&str] = &[
    "user_temp",
    "crash_dumps",
    "error_reports",
    "thumbnail_cache",
    "shader_cache",
    "user_cache",
    "trash",
    crate::cleanup::DOWNLOADS,
];
/// Marcadas quando a pessoa liga a função pela primeira vez.
#[cfg(windows)]
pub const DEFAULT_CATEGORIES: &[&str] = &["user_temp", "crash_dumps", "error_reports"];
#[cfg(not(windows))]
pub const DEFAULT_CATEGORIES: &[&str] = &["user_cache", "trash"];
/// Idades aceitas (dias sem modificação). Nada mais novo que isso é tocado.
pub const MIN_AGE_CHOICES: &[u32] = &[1, 3, 7, 14, 30, 60, 90];
pub const DEFAULT_MIN_AGE_DAYS: u32 = 7;
/// Downloads é pasta pessoal: nunca fica abaixo disto, nem no modo Personalizado.
pub const DOWNLOADS_MIN_AGE_DAYS: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Every {
    Daily,
    Weekly,
    Monthly,
}

impl Every {
    pub fn code(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        [Self::Daily, Self::Weekly, Self::Monthly]
            .into_iter()
            .find(|e| e.code() == code)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoCleanConfig {
    pub enabled: bool,
    pub every: Every,
    /// Hora do dia (0 a 23) em que o Windows deve iniciar a limpeza.
    pub hour: u8,
    pub min_age_days: u32,
    pub categories: Vec<String>,
    /// Modo Personalizado: cada ação tem a própria idade em `ages`.
    pub custom: bool,
    /// Idade (dias) por categoria, só vale com `custom`. Sem entrada, vale `min_age_days`.
    pub ages: Vec<(String, u32)>,
}

impl Default for AutoCleanConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            every: Every::Weekly,
            hour: 12,
            min_age_days: DEFAULT_MIN_AGE_DAYS,
            categories: DEFAULT_CATEGORIES.iter().map(|c| (*c).to_owned()).collect(),
            custom: false,
            ages: Vec::new(),
        }
    }
}

impl AutoCleanConfig {
    /// Mantém só valores aceitos: categorias permitidas (sem repetir), hora de 0 a 23, idade da lista.
    pub fn sanitized(mut self) -> Self {
        let mut seen = Vec::new();
        for c in self.categories {
            if ALLOWED_CATEGORIES.contains(&c.as_str()) && !seen.contains(&c) {
                seen.push(c);
            }
        }
        self.categories = seen;
        let mut ages: Vec<(String, u32)> = Vec::new();
        for (c, d) in self.ages {
            if ALLOWED_CATEGORIES.contains(&c.as_str())
                && MIN_AGE_CHOICES.contains(&d)
                && !ages.iter().any(|(x, _)| *x == c)
            {
                ages.push((c, d));
            }
        }
        self.ages = ages;
        self.hour = self.hour.min(23);
        if !MIN_AGE_CHOICES.contains(&self.min_age_days) {
            self.min_age_days = DEFAULT_MIN_AGE_DAYS;
        }
        self
    }

    /// Idade mínima (dias) que vale para uma categoria. Downloads nunca fica abaixo de 30 dias.
    pub fn age_for(&self, category: &str) -> u32 {
        let base = if self.custom {
            self.ages
                .iter()
                .find(|(c, _)| c == category)
                .map_or(self.min_age_days, |(_, d)| *d)
        } else {
            self.min_age_days
        };
        if category == crate::cleanup::DOWNLOADS {
            base.max(DOWNLOADS_MIN_AGE_DAYS)
        } else {
            base
        }
    }

    pub fn to_settings(&self) -> Vec<(&'static str, String)> {
        vec![
            (
                "auto_clean_enabled",
                if self.enabled { "1" } else { "0" }.to_owned(),
            ),
            ("auto_clean_every", self.every.code().to_owned()),
            ("auto_clean_hour", self.hour.to_string()),
            ("auto_clean_min_age_days", self.min_age_days.to_string()),
            ("auto_clean_categories", self.categories.join(",")),
            (
                "auto_clean_custom",
                if self.custom { "1" } else { "0" }.to_owned(),
            ),
            (
                "auto_clean_ages",
                self.ages
                    .iter()
                    .map(|(c, d)| format!("{c}={d}"))
                    .collect::<Vec<_>>()
                    .join(","),
            ),
        ]
    }

    pub fn from_settings(get: &dyn Fn(&str) -> Option<String>) -> Self {
        let d = Self::default();
        Self {
            enabled: get("auto_clean_enabled").as_deref() == Some("1"),
            every: get("auto_clean_every")
                .and_then(|v| Every::from_code(&v))
                .unwrap_or(d.every),
            hour: get("auto_clean_hour")
                .and_then(|v| v.parse().ok())
                .unwrap_or(d.hour),
            min_age_days: get("auto_clean_min_age_days")
                .and_then(|v| v.parse().ok())
                .unwrap_or(d.min_age_days),
            categories: get("auto_clean_categories").map_or(d.categories, |v| {
                v.split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            }),
            custom: get("auto_clean_custom").as_deref() == Some("1"),
            ages: get("auto_clean_ages").map_or(Vec::new(), |v| {
                v.split(',')
                    .filter_map(|p| {
                        let (c, d) = p.split_once('=')?;
                        Some((c.to_owned(), d.parse().ok()?))
                    })
                    .collect()
            }),
        }
        .sanitized()
    }
}

/// Resultado da última execução automática (guardado como texto nas configurações).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LastRun {
    pub at_ms: i64,
    pub moved: u32,
    pub failed: u32,
    pub skipped_recent: u32,
    pub bytes: u64,
    /// Erro geral (ex.: banco indisponível); nesse caso nada foi movido.
    pub error: Option<String>,
}

impl LastRun {
    pub fn encode(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            self.at_ms,
            self.moved,
            self.failed,
            self.skipped_recent,
            self.bytes,
            self.error.as_deref().unwrap_or("").replace('\n', " ")
        )
    }
    pub fn decode(text: &str) -> Option<Self> {
        let mut l = text.lines();
        let at_ms = l.next()?.parse().ok()?;
        let moved = l.next()?.parse().ok()?;
        let failed = l.next()?.parse().ok()?;
        let skipped_recent = l.next()?.parse().ok()?;
        let bytes = l.next()?.parse().ok()?;
        let error = l.next().filter(|e| !e.is_empty()).map(str::to_owned);
        Some(Self {
            at_ms,
            moved,
            failed,
            skipped_recent,
            bytes,
            error,
        })
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Definição da tarefa do Agendador de Tarefas do Windows: por usuário (só roda com a pessoa
/// logada), sem privilégios elevados, escondida, no máximo 30 minutos, e roda ao ligar se o
/// horário passou com o computador desligado. `bypass_admin_flag` embrulha a chamada para que o
/// modo "sempre como administrador" do Klyn não exija um UAC que ninguém vai ver.
pub fn task_xml(exe: &str, every: Every, hour: u8, bypass_admin_flag: bool) -> String {
    let trigger = match every {
        Every::Daily => "<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>",
        Every::Weekly => {
            "<ScheduleByWeek><WeeksInterval>1</WeeksInterval><DaysOfWeek><Sunday /></DaysOfWeek></ScheduleByWeek>"
        }
        Every::Monthly => concat!(
            "<ScheduleByMonth><DaysOfMonth><Day>1</Day></DaysOfMonth><Months>",
            "<January /><February /><March /><April /><May /><June /><July /><August />",
            "<September /><October /><November /><December /></Months></ScheduleByMonth>"
        ),
    };
    let (command, arguments) = if bypass_admin_flag {
        (
            "cmd.exe".to_owned(),
            format!(
                "/d /c \"set __COMPAT_LAYER=RunAsInvoker&amp;&amp; \"{}\" --auto-clean\"",
                xml_escape(exe)
            ),
        )
    } else {
        (xml_escape(exe), "--auto-clean".to_owned())
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n\
<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\n\
  <RegistrationInfo><Description>Limpeza automatica do Klyn (somente pastas permitidas, via quarentena).</Description></RegistrationInfo>\n\
  <Triggers><CalendarTrigger><StartBoundary>2026-01-01T{hour:02}:00:00</StartBoundary><Enabled>true</Enabled>{trigger}</CalendarTrigger></Triggers>\n\
  <Principals><Principal id=\"Author\"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>\n\
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><ExecutionTimeLimit>PT30M</ExecutionTimeLimit><Hidden>true</Hidden><Priority>7</Priority></Settings>\n\
  <Actions Context=\"Author\"><Exec><Command>{command}</Command><Arguments>{arguments}</Arguments></Exec></Actions>\n\
</Task>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn defaults_are_off_and_conservative() {
        let c = AutoCleanConfig::default();
        assert!(!c.enabled);
        assert_eq!(c.min_age_days, 7);
        assert!(c
            .categories
            .iter()
            .all(|x| ALLOWED_CATEGORIES.contains(&x.as_str())));
        assert!(!c.categories.contains(&"windows_temp".to_owned()));
    }

    #[test]
    fn settings_round_trip_and_bad_values_fall_back() {
        let c = AutoCleanConfig {
            enabled: true,
            every: Every::Daily,
            hour: 3,
            min_age_days: 14,
            categories: vec!["user_temp".into(), "shader_cache".into()],
            custom: true,
            ages: vec![("user_temp".into(), 3), ("shader_cache".into(), 60)],
        };
        let map: HashMap<_, _> = c.to_settings().into_iter().collect();
        let got = AutoCleanConfig::from_settings(&|k| map.get(k).cloned());
        assert_eq!(got, c);

        let bad: HashMap<&str, String> = HashMap::from([
            ("auto_clean_enabled", "1".to_owned()),
            ("auto_clean_hour", "99".to_owned()),
            ("auto_clean_min_age_days", "0".to_owned()),
            (
                "auto_clean_categories",
                "windows_temp,user_temp,user_temp,..".to_owned(),
            ),
        ]);
        let got = AutoCleanConfig::from_settings(&|k| bad.get(k).cloned());
        assert_eq!(got.hour, 23);
        assert_eq!(got.min_age_days, 7);
        assert_eq!(got.categories, vec!["user_temp"]);
    }

    #[test]
    fn downloads_is_never_default_and_never_below_30_days() {
        assert!(!DEFAULT_CATEGORIES.contains(&"downloads"));
        let c = AutoCleanConfig {
            custom: true,
            ages: vec![("downloads".into(), 1), ("user_temp".into(), 1)],
            min_age_days: 1,
            ..AutoCleanConfig::default()
        }
        .sanitized();
        assert_eq!(c.age_for("downloads"), 30);
        assert_eq!(c.age_for("user_temp"), 1);
        let plain = AutoCleanConfig {
            min_age_days: 3,
            ..AutoCleanConfig::default()
        };
        assert_eq!(plain.age_for("downloads"), 30);
        assert_eq!(plain.age_for("user_temp"), 3);
    }

    #[test]
    fn missing_settings_mean_off() {
        assert!(!AutoCleanConfig::from_settings(&|_| None).enabled);
    }

    #[test]
    fn last_run_round_trips() {
        let r = LastRun {
            at_ms: 5,
            moved: 3,
            failed: 1,
            skipped_recent: 9,
            bytes: 1234,
            error: Some("falhou\nmesmo".into()),
        };
        let back = LastRun::decode(&r.encode()).unwrap();
        assert_eq!(back.error.as_deref(), Some("falhou mesmo"));
        assert_eq!(back.bytes, 1234);
        assert_eq!(LastRun::decode("lixo"), None);
    }

    #[test]
    fn task_xml_runs_the_headless_mode_per_user_without_elevation() {
        let x = task_xml(
            "C:\\Program Files\\Klyn\\klyn-desktop.exe",
            Every::Weekly,
            9,
            false,
        );
        assert!(x.contains("T09:00:00"));
        assert!(x.contains("<Arguments>--auto-clean</Arguments>"));
        assert!(x.contains("LeastPrivilege"));
        assert!(x.contains("InteractiveToken"));
        assert!(x.contains("<StartWhenAvailable>true"));
        assert!(x.contains("<Sunday />"));
        let m = task_xml("C:\\a&b\\k.exe", Every::Monthly, 0, true);
        assert!(m.contains("<Day>1</Day>"));
        assert!(m.contains("__COMPAT_LAYER=RunAsInvoker"));
        assert!(m.contains("a&amp;b"));
    }
}

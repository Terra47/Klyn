//! Eventos críticos e erros do Log de Eventos: agrupa por origem e número do evento para
//! mostrar o que se repete, e dá uma dica em português só para casos bem conhecidos.
//! Nada é estimado: contagens e horários vêm dos registros lidos.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Nível 1 do Windows.
    Critical,
    /// Nível 2 do Windows.
    Error,
}

/// Um registro lido do log (já filtrado para crítico e erro).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub log: String,
    pub provider: String,
    pub event_id: u32,
    pub level: Level,
    /// Data e hora UTC como o Windows registra (`2026-12-06T10:15:30.123Z`).
    pub time: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub log: String,
    pub provider: String,
    pub event_id: u32,
    pub level: Level,
    pub count: u32,
    pub last_time: String,
    /// Código da dica (traduzida pela interface), quando o evento é bem conhecido.
    pub hint: Option<&'static str>,
}

/// Máximo de grupos devolvidos.
pub const MAX_GROUPS: usize = 30;

/// Dica para eventos bem conhecidos. `None` quando não há certeza do que significa.
pub fn hint(provider: &str, event_id: u32) -> Option<&'static str> {
    let p = provider.to_lowercase();
    match (p.as_str(), event_id) {
        ("microsoft-windows-kernel-power", 41) => Some("UnexpectedShutdown"),
        ("microsoft-windows-wer-systemerrorreporting", 1001) | ("bugcheck", 1001) => {
            Some("BlueScreen")
        }
        ("microsoft-windows-whea-logger", _) => Some("HardwareError"),
        ("disk", 7 | 11 | 15 | 51 | 153) | ("ntfs", 55 | 98) => Some("DiskProblem"),
        ("service control manager", 7000 | 7001 | 7009 | 7023 | 7031 | 7034) => {
            Some("ServiceFailed")
        }
        ("application error", 1000) | ("application hang", 1002) => Some("AppCrashed"),
        ("microsoft-windows-dns-client", 1014) => None,
        _ => None,
    }
}

/// Agrupa por (log, origem, número, nível). Críticos primeiro, depois os mais frequentes.
pub fn group(records: &[Record]) -> Vec<Group> {
    let mut map: HashMap<(String, String, u32, Level), Group> = HashMap::new();
    for r in records {
        let key = (r.log.clone(), r.provider.clone(), r.event_id, r.level);
        map.entry(key)
            .and_modify(|g| {
                g.count += 1;
                if r.time > g.last_time {
                    g.last_time = r.time.clone();
                }
            })
            .or_insert_with(|| Group {
                log: r.log.clone(),
                provider: r.provider.clone(),
                event_id: r.event_id,
                level: r.level,
                count: 1,
                last_time: r.time.clone(),
                hint: hint(&r.provider, r.event_id),
            });
    }
    let mut out: Vec<Group> = map.into_values().collect();
    out.sort_by(|a, b| {
        a.level
            .cmp(&b.level)
            .then(b.count.cmp(&a.count))
            .then(b.last_time.cmp(&a.last_time))
            .then(a.provider.cmp(&b.provider))
            .then(a.event_id.cmp(&b.event_id))
    });
    out.truncate(MAX_GROUPS);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(provider: &str, id: u32, level: Level, time: &str) -> Record {
        Record {
            log: "System".into(),
            provider: provider.into(),
            event_id: id,
            level,
            time: time.into(),
        }
    }

    #[test]
    fn groups_count_and_keep_latest_time() {
        let g = group(&[
            rec("Disk", 7, Level::Error, "2026-12-01T00:00:00Z"),
            rec("Disk", 7, Level::Error, "2026-12-03T00:00:00Z"),
            rec("Disk", 7, Level::Error, "2026-12-02T00:00:00Z"),
        ]);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].count, 3);
        assert_eq!(g[0].last_time, "2026-12-03T00:00:00Z");
        assert_eq!(g[0].hint, Some("DiskProblem"));
    }

    #[test]
    fn critical_first_then_by_count() {
        let g = group(&[
            rec("A", 1, Level::Error, "2026-12-01T00:00:00Z"),
            rec("A", 1, Level::Error, "2026-12-01T00:00:01Z"),
            rec("B", 2, Level::Critical, "2026-12-01T00:00:00Z"),
            rec("C", 3, Level::Error, "2026-12-01T00:00:00Z"),
        ]);
        let order: Vec<_> = g.iter().map(|x| x.provider.as_str()).collect();
        assert_eq!(order, vec!["B", "A", "C"]);
    }

    #[test]
    fn hints_only_for_known_events() {
        assert_eq!(
            hint("Microsoft-Windows-Kernel-Power", 41),
            Some("UnexpectedShutdown")
        );
        assert_eq!(hint("Whatever", 999), None);
    }

    #[test]
    fn result_is_capped() {
        let records: Vec<_> = (0..100)
            .map(|i| rec("P", i, Level::Error, "2026-12-01T00:00:00Z"))
            .collect();
        assert_eq!(group(&records).len(), MAX_GROUPS);
    }
}

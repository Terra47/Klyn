//! Eventos críticos e de erro dos últimos 7 dias, lidos do journal do systemd com o
//! `journalctl` do próprio sistema (argumentos fixos, só leitura). Sem acesso ao journal
//! completo (usuário fora dos grupos `adm`/`systemd-journal`), o sistema entrega só as
//! mensagens do próprio usuário; o Klyn não tenta contornar isso.

use crate::cmd;
use klyn_platform::model::EventRecord;
use klyn_platform::EventLogSource;

#[derive(Debug, Default)]
pub struct LinuxJournal;

impl EventLogSource for LinuxJournal {
    fn critical_events(&self) -> klyn_platform::Result<Vec<EventRecord>> {
        let mut all = Vec::new();
        for (range, critical) in [("0..2", true), ("3..3", false)] {
            let out = cmd::run(
                "journalctl",
                &[
                    "--no-pager",
                    "-q",
                    "-o",
                    "short-unix",
                    "-n",
                    "200",
                    "--since",
                    "7 days ago",
                    "-p",
                    range,
                ],
                cmd::LONG,
            )
            .unwrap_or_default();
            all.extend(parse(&out, critical));
        }
        Ok(all)
    }
}

/// Converte a saída `short-unix` (`1733900000.123456 host ident[pid]: mensagem`).
pub(crate) fn parse(text: &str, critical: bool) -> Vec<EventRecord> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let secs: i64 = parts.next()?.split('.').next()?.parse().ok()?;
            let _host = parts.next()?;
            let ident = parts.next()?;
            let provider = ident
                .trim_end_matches(':')
                .split('[')
                .next()
                .filter(|p| !p.is_empty())?
                .to_owned();
            let log = if provider == "kernel" || provider.starts_with("systemd") {
                "System"
            } else {
                "Application"
            };
            Some(EventRecord {
                log: log.into(),
                provider,
                event_id: 0,
                critical,
                time: iso_utc(secs),
            })
        })
        .collect()
}

/// Data e hora UTC no formato `AAAA-MM-DDTHH:MM:SSZ`.
pub(crate) fn iso_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Algoritmo de dias civis (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_unix_time() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(1_733_900_000), "2024-12-11T06:53:20Z");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn parses_lines_and_ignores_noise() {
        let text = "1733900000.123456 pc kernel: BUG: soft lockup\n\
                    1733900001.000001 pc sshd[812]: fatal: oops\n\
                    -- No entries --\n";
        let r = parse(text, false);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].log, "System");
        assert_eq!(r[0].provider, "kernel");
        assert_eq!(r[1].log, "Application");
        assert_eq!(r[1].provider, "sshd");
        assert!(!r[1].critical);
    }
}

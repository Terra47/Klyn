//! Serviços do systemd (somente leitura): `systemctl list-units` e `list-unit-files`.
//! Sistemas sem systemd (OpenRC, runit, s6) respondem "não suportado", sem inventar lista.

use crate::cmd;
use klyn_core::plan::ServiceStartMode;
use klyn_platform::model::{Access, ServiceInfo, ServiceState};
use klyn_platform::{PlatformError, ServiceControl};
use std::collections::HashMap;

/// Linhas de `systemctl list-units --type=service --all --plain --no-legend --no-pager`:
/// `UNIT LOAD ACTIVE SUB DESCRIPTION...`
pub fn parse_units(out: &str) -> Vec<(String, ServiceState, String)> {
    out.lines()
        .filter_map(|l| {
            let l = l.trim_start_matches(|c: char| c == '●' || c == '*' || c.is_whitespace());
            let mut it = l.split_whitespace();
            let unit = it.next()?;
            let name = unit.strip_suffix(".service")?;
            let load = it.next()?;
            let active = it.next()?;
            let _sub = it.next()?;
            if load == "not-found" {
                return None;
            }
            let desc: Vec<&str> = it.collect();
            let state = match active {
                "active" | "reloading" => ServiceState::Running,
                "inactive" | "failed" => ServiceState::Stopped,
                _ => ServiceState::Other,
            };
            let display = if desc.is_empty() {
                name.to_owned()
            } else {
                desc.join(" ")
            };
            Some((name.to_owned(), state, display))
        })
        .collect()
}

/// Linhas de `systemctl list-unit-files --type=service --plain --no-legend --no-pager`:
/// `UNIT STATE [PRESET]`.
pub fn parse_unit_files(out: &str) -> HashMap<String, String> {
    out.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let name = it.next()?.strip_suffix(".service")?.to_owned();
            Some((name, it.next()?.to_owned()))
        })
        .collect()
}

pub fn start_mode(state: &str) -> Access<ServiceStartMode> {
    match state {
        "enabled" | "enabled-runtime" => Access::Available(ServiceStartMode::Automatic),
        // Ativada por outra unidade, por socket ou por demanda: só inicia quando preciso.
        "static" | "indirect" | "generated" | "alias" | "transient" => {
            Access::Available(ServiceStartMode::Manual)
        }
        "disabled" | "masked" | "masked-runtime" => Access::Available(ServiceStartMode::Disabled),
        other => Access::Unavailable {
            reason: format!("estado de unidade desconhecido: {other}"),
        },
    }
}

#[derive(Debug, Default)]
pub struct LinuxServices;

impl ServiceControl for LinuxServices {
    fn services(&self) -> Result<Vec<ServiceInfo>, PlatformError> {
        if !std::path::Path::new("/run/systemd/system").is_dir() {
            return Err(PlatformError::Unsupported(
                "serviços: este sistema não usa systemd",
            ));
        }
        let units = cmd::run(
            "systemctl",
            &[
                "list-units",
                "--type=service",
                "--all",
                "--plain",
                "--no-legend",
                "--no-pager",
            ],
            cmd::SHORT,
        )
        .ok_or_else(|| PlatformError::Os("systemctl não respondeu".into()))?;
        let files = cmd::run(
            "systemctl",
            &[
                "list-unit-files",
                "--type=service",
                "--plain",
                "--no-legend",
                "--no-pager",
            ],
            cmd::SHORT,
        )
        .map(|o| parse_unit_files(&o))
        .unwrap_or_default();
        Ok(parse_units(&units)
            .into_iter()
            .map(|(name, state, display_name)| ServiceInfo {
                start_mode: files.get(&name).map_or_else(
                    || Access::Unavailable {
                        reason: "unidade sem arquivo de configuração".into(),
                    },
                    |s| start_mode(s),
                ),
                name,
                display_name,
                state,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_units() {
        let out = "ssh.service loaded active running OpenBSD Secure Shell server\n● foo.service loaded failed failed Foo\nghost.service not-found inactive dead ghost.service\nuser@1000.service loaded active running User Manager\n";
        let u = parse_units(out);
        assert_eq!(u.len(), 3);
        assert_eq!(u[0].0, "ssh");
        assert_eq!(u[0].1, ServiceState::Running);
        assert_eq!(u[0].2, "OpenBSD Secure Shell server");
        assert_eq!(u[1].1, ServiceState::Stopped);
    }

    #[test]
    fn maps_start_modes() {
        let f = parse_unit_files(
            "ssh.service enabled enabled\ncups.service static -\nx.service masked enabled\n",
        );
        assert_eq!(
            start_mode(&f["ssh"]),
            Access::Available(ServiceStartMode::Automatic)
        );
        assert_eq!(
            start_mode(&f["cups"]),
            Access::Available(ServiceStartMode::Manual)
        );
        assert_eq!(
            start_mode(&f["x"]),
            Access::Available(ServiceStartMode::Disabled)
        );
        assert!(matches!(start_mode("???"), Access::Unavailable { .. }));
    }
}

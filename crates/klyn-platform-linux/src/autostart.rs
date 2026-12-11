//! Itens de inicialização no Linux: autostart XDG (`~/.config/autostart` e `/etc/xdg/autostart`)
//! e serviços do systemd do usuário. Ativar ou desativar nunca exige administrador: um item do
//! sistema é desligado por um arquivo `.desktop` com `Hidden=true` na pasta do usuário, que é o
//! mecanismo padrão do XDG, e o arquivo do sistema fica intacto.

use crate::cmd;
use klyn_core::plan::{FailureKind, ItemStatus};
use klyn_platform::model::{SignatureStatus, StartupItem, StartupSource};
use klyn_platform::{PlatformError, StartupRegistry};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Dirs {
    pub user: PathBuf,
    pub system: Vec<PathBuf>,
}

impl Dirs {
    pub fn current() -> Option<Self> {
        let home = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        let sys = std::env::var("XDG_CONFIG_DIRS").unwrap_or_else(|_| "/etc/xdg".into());
        let system = sys
            .split(':')
            .filter(|s| s.starts_with('/'))
            .map(|s| Path::new(s).join("autostart"))
            .collect();
        Some(Self {
            user: home.join("autostart"),
            system,
        })
    }
}

/// Campos de um `.desktop`: valor da primeira ocorrência de `key` na seção `[Desktop Entry]`.
pub fn desktop_value<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    let mut in_entry = false;
    for l in content.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if in_entry {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim());
                }
            }
        }
    }
    None
}

fn is_true(v: Option<&str>) -> bool {
    v.is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

pub fn enabled(content: &str) -> bool {
    !is_true(desktop_value(content, "Hidden"))
        && !desktop_value(content, "X-GNOME-Autostart-enabled")
            .is_some_and(|v| v.eq_ignore_ascii_case("false"))
}

fn valid_file_name(n: &str) -> bool {
    n.ends_with(".desktop")
        && !n.starts_with('.')
        && n.len() < 200
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@' | '+'))
}

fn valid_unit(n: &str) -> bool {
    n.ends_with(".service")
        && n.len() < 200
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@' | ':'))
}

pub fn read_items(dirs: &Dirs) -> Vec<StartupItem> {
    let mut out: Vec<StartupItem> = Vec::new();
    let user_overrides = |file: &str| fs::read_to_string(dirs.user.join(file)).ok();
    let mut scan = |dir: &Path, source: StartupSource, tag: &str| {
        let Ok(rd) = fs::read_dir(dir) else { return };
        let mut names: Vec<String> = rd
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(str::to_owned))
            .filter(|n| valid_file_name(n))
            .collect();
        names.sort();
        for file in names {
            let Ok(content) = fs::read_to_string(dir.join(&file)) else {
                continue;
            };
            if desktop_value(&content, "Type").is_some_and(|t| t != "Application") {
                continue;
            }
            let id = format!("{tag}:{file}");
            if out.iter().any(|i| i.id == id) {
                continue;
            }
            let on = if source == StartupSource::XdgAutostartUser {
                enabled(&content)
            } else {
                enabled(&content) && user_overrides(&file).is_none_or(|u| enabled(&u))
            };
            out.push(StartupItem {
                id,
                name: desktop_value(&content, "Name").map_or_else(
                    || file.trim_end_matches(".desktop").to_owned(),
                    str::to_owned,
                ),
                command: desktop_value(&content, "Exec")
                    .unwrap_or_default()
                    .to_owned(),
                source,
                enabled: on,
                publisher: None,
                signature: SignatureStatus::Unknown,
            });
        }
    };
    scan(&dirs.user, StartupSource::XdgAutostartUser, "xdg-user");
    for d in &dirs.system {
        scan(d, StartupSource::XdgAutostartAll, "xdg-system");
    }
    out
}

/// `systemctl --user list-unit-files --type=service` com `enabled`.
pub fn parse_user_units(out: &str) -> Vec<(String, bool)> {
    out.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let unit = it.next()?;
            let state = it.next()?;
            valid_unit(unit).then_some(())?;
            matches!(state, "enabled" | "disabled").then(|| (unit.to_owned(), state == "enabled"))
        })
        .collect()
}

fn user_units() -> Vec<StartupItem> {
    let Some(out) = cmd::run(
        "systemctl",
        &[
            "--user",
            "list-unit-files",
            "--type=service",
            "--plain",
            "--no-legend",
            "--no-pager",
        ],
        cmd::SHORT,
    ) else {
        return Vec::new();
    };
    parse_user_units(&out)
        .into_iter()
        .map(|(unit, on)| StartupItem {
            id: format!("systemd-user:{unit}"),
            name: unit.trim_end_matches(".service").to_owned(),
            command: unit,
            source: StartupSource::SystemdUser,
            enabled: on,
            publisher: None,
            signature: SignatureStatus::Unknown,
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct LinuxStartup;

impl StartupRegistry for LinuxStartup {
    fn startup_items(&self) -> Result<Vec<StartupItem>, PlatformError> {
        let dirs = Dirs::current().ok_or_else(|| {
            PlatformError::Os("pasta de configuração do usuário não encontrada".into())
        })?;
        let mut items = read_items(&dirs);
        // Um serviço de usuário só faz sentido com systemd de usuário em execução.
        if std::env::var_os("XDG_RUNTIME_DIR").is_some() {
            items.extend(user_units());
        }
        Ok(items)
    }
}

fn failed(kind: FailureKind, detail: &str) -> ItemStatus {
    ItemStatus::Failed {
        kind,
        detail: Some(detail.into()),
    }
}

fn without_hidden(content: &str) -> String {
    content
        .lines()
        .filter(|l| {
            let k = l.split('=').next().unwrap_or("").trim();
            k != "Hidden" && k != "X-GNOME-Autostart-enabled"
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn with_hidden(content: &str) -> String {
    let base = without_hidden(content);
    let mut out = Vec::new();
    let mut put = false;
    for l in base.lines() {
        out.push(l.to_owned());
        if !put && l.trim() == "[Desktop Entry]" {
            out.push("Hidden=true".into());
            put = true;
        }
    }
    if !put {
        out.insert(0, "[Desktop Entry]\nHidden=true".into());
    }
    out.join("\n") + "\n"
}

pub fn set_enabled_in(dirs: &Dirs, item_id: &str, enabled_now: bool) -> ItemStatus {
    let Some((tag, name)) = item_id.split_once(':') else {
        return failed(FailureKind::NotFound, "item de inicialização inválido");
    };
    match tag {
        "xdg-user" | "xdg-system" => {
            if !valid_file_name(name) {
                return failed(FailureKind::PolicyDenied, "nome de arquivo recusado");
            }
            let user_file = dirs.user.join(name);
            if tag == "xdg-user" {
                let Ok(content) = fs::read_to_string(&user_file) else {
                    return failed(FailureKind::NotFound, "o item não existe mais");
                };
                let new = if enabled_now {
                    without_hidden(&content) + "\n"
                } else {
                    with_hidden(&content)
                };
                return write(&user_file, &new);
            }
            if enabled_now {
                match fs::remove_file(&user_file) {
                    Ok(()) => ItemStatus::Succeeded,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => ItemStatus::Skipped,
                    Err(_) => failed(
                        FailureKind::AccessDenied,
                        "não foi possível remover o ajuste do usuário",
                    ),
                }
            } else {
                let Some(content) = dirs
                    .system
                    .iter()
                    .find_map(|d| fs::read_to_string(d.join(name)).ok())
                else {
                    return failed(FailureKind::NotFound, "o item não existe mais");
                };
                if let Some(p) = user_file.parent() {
                    let _ = fs::create_dir_all(p);
                }
                write(&user_file, &with_hidden(&content))
            }
        }
        "systemd-user" => {
            if !valid_unit(name) {
                return failed(FailureKind::PolicyDenied, "nome de unidade recusado");
            }
            let verb = if enabled_now { "enable" } else { "disable" };
            match cmd::run("systemctl", &["--user", verb, name], cmd::SHORT) {
                Some(_) => ItemStatus::Succeeded,
                None => failed(FailureKind::Other, "o systemd do usuário recusou a mudança"),
            }
        }
        _ => failed(FailureKind::PolicyDenied, "tipo de item não suportado"),
    }
}

fn write(path: &Path, content: &str) -> ItemStatus {
    match fs::write(path, content) {
        Ok(()) => ItemStatus::Succeeded,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            failed(FailureKind::AccessDenied, "sem permissão para gravar")
        }
        Err(_) => failed(FailureKind::Other, "não foi possível gravar o arquivo"),
    }
}

pub fn set_startup_enabled(item_id: &str, enabled: bool) -> ItemStatus {
    match Dirs::current() {
        Some(d) => set_enabled_in(&d, item_id, enabled),
        None => failed(
            FailureKind::NotFound,
            "pasta de configuração não encontrada",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static N: AtomicU32 = AtomicU32::new(0);

    fn dirs() -> (Dirs, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "klyn-auto-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let d = Dirs {
            user: base.join("home/autostart"),
            system: vec![base.join("etc/autostart")],
        };
        fs::create_dir_all(&d.user).expect("user");
        fs::create_dir_all(&d.system[0]).expect("sys");
        (d, base)
    }

    const APP: &str =
        "[Desktop Entry]\nType=Application\nName=Meu App\nExec=/usr/bin/meuapp --bg\n";

    #[test]
    fn reads_user_and_system_items() {
        let (d, base) = dirs();
        fs::write(d.user.join("a.desktop"), APP).expect("w");
        fs::write(
            d.system[0].join("b.desktop"),
            APP.replace("Meu App", "Do Sistema"),
        )
        .expect("w");
        fs::write(d.user.join("b.desktop"), "[Desktop Entry]\nHidden=true\n").expect("w");
        let items = read_items(&d);
        let a = items
            .iter()
            .find(|i| i.id == "xdg-user:a.desktop")
            .expect("a");
        assert!(a.enabled);
        assert_eq!(a.name, "Meu App");
        assert_eq!(a.command, "/usr/bin/meuapp --bg");
        let b = items
            .iter()
            .find(|i| i.id == "xdg-system:b.desktop")
            .expect("b");
        assert!(!b.enabled, "o ajuste do usuário desliga o item do sistema");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn toggles_user_and_system_items() {
        let (d, base) = dirs();
        fs::write(d.user.join("a.desktop"), APP).expect("w");
        fs::write(d.system[0].join("b.desktop"), APP).expect("w");
        assert_eq!(
            set_enabled_in(&d, "xdg-user:a.desktop", false),
            ItemStatus::Succeeded
        );
        assert!(
            !read_items(&d)
                .iter()
                .find(|i| i.id == "xdg-user:a.desktop")
                .expect("a")
                .enabled
        );
        assert_eq!(
            set_enabled_in(&d, "xdg-user:a.desktop", true),
            ItemStatus::Succeeded
        );
        assert!(
            read_items(&d)
                .iter()
                .find(|i| i.id == "xdg-user:a.desktop")
                .expect("a")
                .enabled
        );
        assert_eq!(
            set_enabled_in(&d, "xdg-system:b.desktop", false),
            ItemStatus::Succeeded
        );
        assert!(d.user.join("b.desktop").exists());
        assert!(fs::read_to_string(d.system[0].join("b.desktop"))
            .expect("r")
            .contains("Exec="));
        assert!(
            !read_items(&d)
                .iter()
                .find(|i| i.id == "xdg-system:b.desktop")
                .expect("b")
                .enabled
        );
        assert_eq!(
            set_enabled_in(&d, "xdg-system:b.desktop", true),
            ItemStatus::Succeeded
        );
        assert!(!d.user.join("b.desktop").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn rejects_path_tricks() {
        let (d, base) = dirs();
        for id in [
            "xdg-user:../x.desktop",
            "xdg-user:/etc/passwd",
            "xdg-user:a/b.desktop",
            "xdg-user:.hidden.desktop",
            "x:y",
            "semdoispontos",
        ] {
            assert!(
                matches!(set_enabled_in(&d, id, false), ItemStatus::Failed { .. }),
                "{id}"
            );
        }
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn parses_user_units() {
        let u = parse_user_units(
            "a.service enabled -\nb.service disabled -\nc.service static -\nd@.service enabled -\n",
        );
        assert_eq!(
            u,
            vec![
                ("a.service".into(), true),
                ("b.service".into(), false),
                ("d@.service".into(), true)
            ]
        );
    }
}

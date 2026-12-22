//! Integração com a sessão do usuário: abrir páginas e pastas, mostrar o item no gerenciador de
//! arquivos, notificações e o agendamento da limpeza automática (timer do systemd do usuário).

use crate::cmd;
use klyn_core::autoclean::Every;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn spawn_detached(program: &str, args: &[&str]) -> Result<(), String> {
    let exe = cmd::find(program).ok_or_else(|| format!("{program} não está instalado"))?;
    Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{program}: {e}"))
}

/// Só endereços `https://` sem espaços nem caracteres de controle.
pub fn open_https_page(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_control() || c == ' ') {
        return Err("endereço não permitido".into());
    }
    spawn_detached("xdg-open", &[url])
}

fn safe_posix(path: &str) -> bool {
    path.starts_with('/')
        && !path.chars().any(char::is_control)
        && !path.split('/').any(|c| c == "..")
}

/// A pasta mais próxima que ainda existe, subindo a partir do pai de `path`.
pub fn existing_parent(path: &str) -> Option<PathBuf> {
    let mut dir = Path::new(path).parent();
    while let Some(d) = dir {
        if d.is_dir() {
            return Some(d.to_path_buf());
        }
        dir = d.parent();
    }
    None
}

/// Abre a pasta onde um item estava (só a pasta, nunca o item).
pub fn open_folder_of(path: &str) -> Result<(), String> {
    if !safe_posix(path) {
        return Err("caminho não permitido".into());
    }
    let dir = existing_parent(path).ok_or("a pasta não existe mais")?;
    spawn_detached("xdg-open", &[&dir.to_string_lossy()])
}

/// Mostra o arquivo selecionado no gerenciador de arquivos (FileManager1 do freedesktop.org);
/// sem ele, abre a pasta que o contém.
pub fn reveal_in_file_manager(path: &str) -> Result<(), String> {
    if !safe_posix(path) {
        return Err("caminho não permitido".into());
    }
    if !Path::new(path).exists() {
        return Err("o arquivo não existe mais".into());
    }
    let uri = format!("file://{}", crate::fs::trash_encode(path));
    let arg = format!("['{uri}']");
    let shown = cmd::run(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.FileManager1",
            "--object-path",
            "/org/freedesktop/FileManager1",
            "--method",
            "org.freedesktop.FileManager1.ShowItems",
            &arg,
            "",
        ],
        cmd::SHORT,
    )
    .is_some();
    if shown {
        return Ok(());
    }
    open_folder_of(path)
}

/// Notificação da área de trabalho (libnotify). Falha vira erro devolvido, nunca trava.
/// `Some(false)` se a sessão não tem host de bandeja (StatusNotifierWatcher), como o GNOME sem
/// extensão de indicadores; `None` se não foi possível perguntar ao barramento.
pub fn tray_host_available() -> Option<bool> {
    let out = cmd::run(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.DBus",
            "--object-path",
            "/org/freedesktop/DBus",
            "--method",
            "org.freedesktop.DBus.NameHasOwner",
            "org.kde.StatusNotifierWatcher",
        ],
        cmd::SHORT,
    )?;
    parse_name_has_owner(&out)
}

pub fn parse_name_has_owner(out: &str) -> Option<bool> {
    match out.trim() {
        "(true,)" => Some(true),
        "(false,)" => Some(false),
        _ => None,
    }
}

pub fn notify(title: &str, body: &str) -> Result<(), String> {
    cmd::run(
        "notify-send",
        &["-a", "Klyn", "--", title, body],
        cmd::SHORT,
    )
    .map(|_| ())
    .ok_or_else(|| "notify-send não disponível ou notificações desligadas".to_owned())
}

// ------------------------------------------------------------ limpeza agendada

const UNIT: &str = "klyn-autoclean";

fn unit_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|d| d.join("systemd/user"))
}

pub fn on_calendar(every: Every, hour: u8) -> String {
    let h = hour.min(23);
    match every {
        Every::Daily => format!("*-*-* {h:02}:00:00"),
        Every::Weekly => format!("Sun *-*-* {h:02}:00:00"),
        Every::Monthly => format!("*-*-01 {h:02}:00:00"),
    }
}

/// Texto das duas unidades. `exe` não pode ter aspas, `%` nem caracteres de controle.
pub fn unit_files(exe: &str, every: Every, hour: u8) -> Result<(String, String), String> {
    if !exe.starts_with('/')
        || exe
            .chars()
            .any(|c| c.is_control() || c == '"' || c == '%' || c == '\\')
    {
        return Err("caminho do executável não permitido".into());
    }
    let service = format!(
        "[Unit]\nDescription=Limpeza automatica do Klyn (somente pastas permitidas, via quarentena)\n\n[Service]\nType=oneshot\nExecStart=\"{exe}\" --auto-clean\nNice=10\nIOSchedulingClass=idle\nTimeoutStartSec=30min\n"
    );
    let timer = format!(
        "[Unit]\nDescription=Agenda da limpeza automatica do Klyn\n\n[Timer]\nOnCalendar={}\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n",
        on_calendar(every, hour)
    );
    Ok((service, timer))
}

pub fn schedule_exists() -> bool {
    cmd::run(
        "systemctl",
        &["--user", "is-enabled", &format!("{UNIT}.timer")],
        cmd::SHORT,
    )
    .is_some()
}

pub fn schedule_install(exe: &str, every: Every, hour: u8) -> Result<(), String> {
    let (service, timer) = unit_files(exe, every, hour)?;
    let dir = unit_dir().ok_or("pasta de configuração do usuário não encontrada")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{UNIT}.service")), service).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{UNIT}.timer")), timer).map_err(|e| e.to_string())?;
    let run = |args: &[&str]| cmd::run("systemctl", args, cmd::SHORT).is_some();
    if !run(&["--user", "daemon-reload"])
        || !run(&["--user", "enable", "--now", &format!("{UNIT}.timer")])
    {
        return Err("o systemd do usuário recusou o agendamento".into());
    }
    Ok(())
}

pub fn schedule_remove() -> Result<(), String> {
    let _ = cmd::run(
        "systemctl",
        &["--user", "disable", "--now", &format!("{UNIT}.timer")],
        cmd::SHORT,
    );
    if let Some(dir) = unit_dir() {
        for ext in ["service", "timer"] {
            let _ = std::fs::remove_file(dir.join(format!("{UNIT}.{ext}")));
        }
    }
    let _ = cmd::run("systemctl", &["--user", "daemon-reload"], cmd::SHORT);
    Ok(())
}

// ------------------------------------------------------------------- Modo Foco

/// Perfil de energia ativo (power-profiles-daemon).
pub fn power_profile() -> Result<String, String> {
    cmd::run("powerprofilesctl", &["get"], cmd::SHORT)
        .map(|s| s.trim().to_owned())
        .filter(|s| matches!(s.as_str(), "performance" | "balanced" | "power-saver"))
        .ok_or_else(|| "o perfil de energia não está disponível (power-profiles-daemon)".into())
}

pub fn set_power_profile(profile: &str) -> Result<(), String> {
    if !matches!(profile, "performance" | "balanced" | "power-saver") {
        return Err("perfil recusado".into());
    }
    cmd::run("powerprofilesctl", &["set", profile], cmd::SHORT)
        .map(|_| ())
        .ok_or_else(|| "o perfil de energia não aceitou a mudança".into())
}

/// A janela ativa está em tela cheia? Só no X11 (xprop); no Wayland não há forma padrão e a
/// resposta é "não", sem fingir.
pub fn fullscreen_active() -> bool {
    let Some(root) = cmd::run("xprop", &["-root", "_NET_ACTIVE_WINDOW"], cmd::SHORT) else {
        return false;
    };
    let Some(id) = parse_active_window(&root) else {
        return false;
    };
    cmd::run("xprop", &["-id", &id, "_NET_WM_STATE"], cmd::SHORT)
        .is_some_and(|s| s.contains("_NET_WM_STATE_FULLSCREEN"))
}

/// Nome (`/proc/<pid>/comm`) do programa dono da janela ativa. Só no X11 (xprop); no Wayland não
/// há forma padrão e a resposta é `None`, sem fingir.
pub fn active_window_program() -> Option<String> {
    let root = cmd::run("xprop", &["-root", "_NET_ACTIVE_WINDOW"], cmd::SHORT)?;
    let id = parse_active_window(&root)?;
    let out = cmd::run("xprop", &["-id", &id, "_NET_WM_PID"], cmd::SHORT)?;
    let pid = parse_wm_pid(&out)?;
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let comm = comm.trim();
    (!comm.is_empty()).then(|| comm.to_owned())
}

/// `_NET_WM_PID(CARDINAL) = 4242` -> `4242`.
pub fn parse_wm_pid(out: &str) -> Option<u32> {
    out.split('=')
        .nth(1)?
        .trim()
        .parse()
        .ok()
        .filter(|p| *p > 0)
}

/// `_NET_ACTIVE_WINDOW(WINDOW): window id # 0x3a00007` -> `0x3a00007`.
pub fn parse_active_window(out: &str) -> Option<String> {
    let id = out.split('#').nth(1)?.trim();
    (id.starts_with("0x")
        && id.len() > 2
        && id.len() < 20
        && id[2..].chars().all(|c| c.is_ascii_hexdigit())
        && id != "0x0")
        .then(|| id.to_owned())
}

// ------------------------------------------------------------ encerrar processo

/// Encerra um processo do próprio usuário: confere a identidade (nome em `/proc/<pid>/comm`),
/// pede TERM e, se ele ainda estiver vivo depois de 3 s, KILL.
pub fn end_process_safely(
    pid: u32,
    image_name: &str,
    policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    use klyn_core::plan::{FailureKind, ItemStatus, Operation};
    use klyn_core::policy::Verdict;
    let failed = |kind, d: &str| ItemStatus::Failed {
        kind,
        detail: Some(d.to_owned()),
    };
    let op = Operation::EndProcess {
        pid,
        image_name: image_name.to_owned(),
    };
    if let Verdict::Deny(r) = policy.check(&op) {
        return failed(
            FailureKind::PolicyDenied,
            &format!("recusado pela política: {r:?}"),
        );
    }
    let Ok(comm) = std::fs::read_to_string(format!("/proc/{pid}/comm")) else {
        return ItemStatus::Skipped;
    };
    if comm.trim() != image_name {
        return failed(
            FailureKind::TargetChanged,
            "o processo mudou desde que o plano foi aprovado",
        );
    }
    let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok();
    let path = path.as_ref().map(|p| p.to_string_lossy().into_owned());
    if policy.is_protected_process(pid, image_name, path.as_deref()) {
        return failed(FailureKind::PolicyDenied, "processo protegido");
    }
    let sig = |s: &str| cmd::run("kill", &[s, "--", &pid.to_string()], cmd::SHORT).is_some();
    if !sig("-TERM") {
        return failed(
            FailureKind::AccessDenied,
            "o sistema não permitiu encerrar este processo",
        );
    }
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if !Path::new(&format!("/proc/{pid}")).exists() {
            return ItemStatus::Succeeded;
        }
    }
    let _ = sig("-KILL");
    std::thread::sleep(std::time::Duration::from_millis(300));
    if Path::new(&format!("/proc/{pid}")).exists() {
        failed(FailureKind::InUse, "o processo continuou ativo")
    } else {
        ItemStatus::Succeeded
    }
}

/// Congela (`SIGSTOP`) ou retoma (`SIGCONT`) um processo, conferindo o nome antes.
pub fn signal_process(pid: u32, name: &str, stop: bool) -> Result<(), String> {
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .map_err(|_| "o processo não existe mais")?;
    if comm.trim() != name {
        return Err("o processo mudou".into());
    }
    let s = if stop { "-STOP" } else { "-CONT" };
    cmd::run("kill", &[s, "--", &pid.to_string()], cmd::SHORT)
        .map(|_| ())
        .ok_or_else(|| "o sistema não permitiu".into())
}

#[cfg(test)]
mod tests {
    use super::parse_wm_pid;

    #[test]
    fn parses_wm_pid() {
        assert_eq!(parse_wm_pid("_NET_WM_PID(CARDINAL) = 4242\n"), Some(4242));
        assert_eq!(parse_wm_pid("_NET_WM_PID:  not found.\n"), None);
        assert_eq!(parse_wm_pid("_NET_WM_PID(CARDINAL) = 0"), None);
    }

    use super::*;

    #[test]
    fn name_has_owner_output() {
        assert_eq!(parse_name_has_owner("(true,)\n"), Some(true));
        assert_eq!(parse_name_has_owner("(false,)"), Some(false));
        assert_eq!(parse_name_has_owner("erro"), None);
    }

    #[test]
    fn calendar_expressions() {
        assert_eq!(on_calendar(Every::Daily, 3), "*-*-* 03:00:00");
        assert_eq!(on_calendar(Every::Weekly, 12), "Sun *-*-* 12:00:00");
        assert_eq!(on_calendar(Every::Monthly, 99), "*-*-01 23:00:00");
    }

    #[test]
    fn unit_files_quote_and_reject_bad_paths() {
        let (s, t) = unit_files("/opt/Klyn App/klyn-desktop", Every::Weekly, 12).unwrap();
        assert!(s.contains("ExecStart=\"/opt/Klyn App/klyn-desktop\" --auto-clean"));
        assert!(t.contains("Persistent=true") && t.contains("OnCalendar=Sun *-*-* 12:00:00"));
        for bad in ["relativo", "/a\"b", "/a%b", "/a\nb", "/a\\b"] {
            assert!(unit_files(bad, Every::Daily, 1).is_err(), "{bad}");
        }
    }

    #[test]
    fn active_window_parsing_and_urls() {
        assert_eq!(
            parse_active_window("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x3a00007\n"),
            Some("0x3a00007".into())
        );
        assert_eq!(
            parse_active_window("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x0"),
            None
        );
        assert_eq!(parse_active_window("lixo # 0xZZ"), None);
        assert!(open_https_page("http://x.com").is_err());
        assert!(open_https_page("https://a b").is_err());
        assert!(open_folder_of("relativo/x").is_err());
        assert!(open_folder_of("/a/../b").is_err());
        assert!(set_power_profile("turbo").is_err());
    }

    #[test]
    fn refuses_to_end_a_process_whose_name_changed() {
        let p = klyn_core::policy::Policy::new(klyn_core::policy::PolicyContext {
            current_user: "ana".into(),
            own_pid: 1,
        });
        let me = std::process::id();
        let st = end_process_safely(me, "nome-errado", &p);
        assert!(
            matches!(st, klyn_core::plan::ItemStatus::Failed { .. }),
            "{st:?}"
        );
    }
}

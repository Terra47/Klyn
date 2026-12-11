//! Políticas de segurança do núcleo (KLYN_GUIDE.md, seção 10). Toda operação que altera o sistema
//! passa por aqui antes de virar um plano aprovado, e o auxiliar elevado repete a verificação.
//!
//! As listas abaixo aguardam revisão do mantenedor. São conservadoras: na dúvida, recusam ou
//! exigem confirmação reforçada.

use crate::path::{NormalizedPath, PathError};
use crate::plan::{Operation, ServiceStartMode};
use serde::{Deserialize, Serialize};

/// Motivo (legível por máquina) de uma recusa. A interface traduz; o núcleo não escreve frases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DenyReason {
    InvalidPath(PathError),
    VolumeRoot,
    WindowsDirectory,
    ProgramFiles,
    ProgramData,
    SystemVolumeInformation,
    RecycleBin,
    BootOrSystemFile,
    UsersDirectory,
    OtherUserProfile,
    ProfileRoot,
    UserRegistryHive,
    ProtectedService,
    CriticalProcess,
    OwnProcess,
    ProtectedApp,
    InvalidAppId,
    InvalidDescription,
    /// Linux: pasta do sistema (`/usr`, `/etc`, `/boot`, `/dev`...).
    SystemDirectory,
    /// Linux: chaves e credenciais do usuário (`.ssh`, `.gnupg`...).
    UserSecrets,
}

/// Motivo de exigir confirmação reforçada (além da aprovação normal do plano).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfirmReason {
    UserDataFolder,
    SharedProfile,
    UnknownService,
    ShellProcess,
    UninstallApp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Allow,
    RequireStrongConfirmation(ConfirmReason),
    Deny(DenyReason),
}

/// Contexto do usuário e do processo atual, necessário para decidir (perfil próprio, PID próprio).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyContext {
    /// Nome da pasta de perfil do usuário atual (ex.: `Ana`), sem o caminho.
    pub current_user: String,
    /// PID do processo do Klyn, que nunca pode ser encerrado por um plano.
    pub own_pid: u32,
}

/// Conjunto de políticas. Sem estado mutável: o mesmo valor serve ao app e ao auxiliar elevado.
#[derive(Debug, Clone)]
pub struct Policy {
    ctx: PolicyContext,
    /// Linux: componentes da pasta pessoal do usuário (`["home", "ana"]`). Sem ela vale
    /// `/home/<usuário>`.
    home: Option<Vec<String>>,
}

/// Pastas dentro de `C:\Windows` que podem ser limpas (somente o conteúdo, nunca a pasta em si).
const WINDOWS_CLEANABLE: &[&str] = &["temp"];

/// Pastas de dados do usuário: limpar exige confirmação reforçada.
const USER_DATA_FOLDERS: &[&str] = &[
    "documents",
    "desktop",
    "pictures",
    "music",
    "videos",
    "downloads",
    "onedrive",
    "contacts",
    "favorites",
    "saved games",
    "searches",
    "links",
];

/// Serviços cuja alteração é sempre recusada. Nomes de serviço em minúsculas.
/// Trechos de nome (minúsculos) de componentes que o sistema, drivers ou o próprio Klyn
/// usam. Lista inicial, a revisar junto com as demais listas de proteção.
const PROTECTED_APP_MARKERS: &[&str] = &[
    "klyn",
    "webview2",
    "microsoft visual c++",
    "microsoft .net",
    "windows driver package",
    "microsoft update health",
    "windows subsystem",
    "microsoft edge update",
];

const PROTECTED_SERVICES: &[&str] = &[
    // Linux (systemd). Todo `systemd-*` e `getty@*` também é protegido por prefixo.
    "dbus",
    "dbus-broker",
    "polkit",
    "networkmanager",
    "wpa_supplicant",
    "gdm",
    "gdm3",
    "sddm",
    "lightdm",
    "accounts-daemon",
    "udisks2",
    "upower",
    "apparmor",
    "ufw",
    "firewalld",
    "auditd",
    "rsyslog",
    "cron",
    "crond",
    "ssh",
    "sshd",
    "snapd",
    "packagekit",
    "user@",
    "polkitd",
    "multipathd",
    "lvm2-monitor",
    "irqbalance",
    "rpcss",
    "rpceptmapper",
    "dcomlaunch",
    "lsm",
    "samss",
    "winmgmt",
    "eventlog",
    "eventsystem",
    "bfe",
    "mpssvc",
    "windefend",
    "wdnissvc",
    "sense",
    "securityhealthservice",
    "wscsvc",
    "cryptsvc",
    "keyiso",
    "dhcp",
    "dnscache",
    "nsi",
    "nlasvc",
    "netprofm",
    "lanmanworkstation",
    "profsvc",
    "power",
    "plugplay",
    "trustedinstaller",
    "wuauserv",
    "schedule",
    "gpsvc",
    "brokerinfrastructure",
    "coremessagingregistrar",
    "systemeventsbroker",
    "timebrokersvc",
    "usermanager",
    "sens",
    "msiserver",
    "appinfo",
    "lsass",
    "termservice",
];

/// Processos que nunca podem ser encerrados. Nomes de imagem em minúsculas.
const CRITICAL_PROCESSES: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "securityhealthservice.exe",
    "audiodg.exe",
    "sihost.exe",
    "ctfmon.exe",
    "klyn-desktop.exe",
    "klyn-helper.exe",
    // Linux (nomes de `comm`, até 15 caracteres).
    "systemd",
    "init",
    "kthreadd",
    "dbus-daemon",
    "dbus-broker",
    "dbus-broker-lau",
    "xorg",
    "xwayland",
    "gnome-shell",
    "gnome-session-b",
    "plasmashell",
    "kwin_x11",
    "kwin_wayland",
    "mutter",
    "xfwm4",
    "xfce4-session",
    "cinnamon",
    "sddm",
    "gdm",
    "gdm3",
    "lightdm",
    "pipewire",
    "wireplumber",
    "pulseaudio",
    "polkitd",
    "networkmanager",
    "wpa_supplicant",
    "sshd",
    "systemd-journal",
    "systemd-logind",
    "systemd-udevd",
    "systemd-resolve",
    "udevd",
    "agetty",
    "login",
    "klyn-desktop",
    "klyn-helper",
];

/// Programas de usuário que moram dentro da pasta do Windows e podem ser encerrados sem risco.
const USER_APPS_IN_WINDOWS_DIR: &[&str] = &[
    "notepad.exe",
    "mspaint.exe",
    "wordpad.exe",
    "cmd.exe",
    "powershell.exe",
    "calculatorapp.exe",
];

/// Executável protegido pelo CAMINHO (não só pelo nome): tudo que vive na pasta do Windows
/// (System32, SysWOW64, WinSxS, SystemApps, o próprio explorer.exe...) e o Microsoft Defender.
/// Aceita `/` e `\` e ignora maiúsculas; qualquer letra de unidade.
pub fn is_protected_image_path(path: &str) -> bool {
    if path.trim().starts_with('/') {
        return is_protected_posix_image(path.trim());
    }
    let norm = path.trim().replace('/', "\\").to_lowercase();
    let norm = norm.trim_start_matches("\\\\?\\");
    let rest = match norm.split_once(":\\") {
        Some((drive, rest)) if drive.len() == 1 => rest,
        _ => return true, // caminho que não parece de unidade local: na dúvida, protege
    };
    let base = rest.rsplit('\\').next().unwrap_or(rest);
    if rest.starts_with("windows\\") {
        return !USER_APPS_IN_WINDOWS_DIR.contains(&base);
    }
    rest.starts_with("program files\\windows defender\\")
        || rest.starts_with("programdata\\microsoft\\windows defender\\")
        || rest.starts_with("program files\\windowsapps\\microsoft.windows")
}

/// Pastas pessoais com nome padrão do XDG (inglês e português): limpar pede confirmação reforçada.
const POSIX_USER_DATA_FOLDERS: &[&str] = &[
    "Documents",
    "Desktop",
    "Pictures",
    "Music",
    "Videos",
    "Downloads",
    "Templates",
    "Public",
    "Documentos",
    "Imagens",
    "Músicas",
    "Vídeos",
    "Transferências",
    "Área de Trabalho",
    "Modelos",
    "Público",
];

/// Pastas ocultas do usuário com credenciais e chaves.
const POSIX_SECRET_FOLDERS: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".pki",
    ".password-store",
    ".aws",
    ".kube",
    ".config/gcloud",
    ".local/share/keyrings",
    ".local/share/kwalletd",
];

/// `inner` = componentes depois da pasta pessoal.
fn check_posix_home(inner: &[&str]) -> Verdict {
    let [top, below @ ..] = inner else {
        return Verdict::Deny(DenyReason::ProfileRoot);
    };
    let joined = inner.join("/");
    if POSIX_SECRET_FOLDERS
        .iter()
        .any(|s| joined == *s || joined.starts_with(&format!("{s}/")))
    {
        return Verdict::Deny(DenyReason::UserSecrets);
    }
    if top.starts_with('.') {
        // As pastas ocultas e os arquivos de configuração do topo não são apagáveis; o conteúdo
        // delas (ex.: `.cache/mozilla`) é. Duas pastas-mãe do XDG também são só contêiner.
        return match (*top, below) {
            (_, []) => Verdict::Deny(DenyReason::ProfileRoot),
            (".local", [one]) | (".var", [one]) if *one == "share" || *one == "app" => {
                Verdict::Deny(DenyReason::ProfileRoot)
            }
            _ => Verdict::Allow,
        };
    }
    if POSIX_USER_DATA_FOLDERS.contains(top) {
        return Verdict::RequireStrongConfirmation(ConfirmReason::UserDataFolder);
    }
    Verdict::Allow
}

/// Linux: pacotes de que o sistema depende (base, kernel, gerenciadores, sessão gráfica, rede) e
/// os metapacotes que arrastam o ambiente inteiro. Só vale para pacotes da distribuição.
fn is_protected_linux_package(app_id: &str, package: &str) -> bool {
    const EXACT: &[&str] = &[
        "systemd",
        "udev",
        "dbus",
        "dbus-broker",
        "dbus-daemon",
        "polkit",
        "policykit-1",
        "polkitd",
        "apt",
        "dpkg",
        "rpm",
        "dnf",
        "yum",
        "zypper",
        "pacman",
        "glibc",
        "libc6",
        "bash",
        "coreutils",
        "util-linux",
        "sudo",
        "grub",
        "grub2",
        "shim",
        "shim-signed",
        "networkmanager",
        "network-manager",
        "wpa_supplicant",
        "wpasupplicant",
        "xorg",
        "xorg-server",
        "xserver-xorg",
        "xwayland",
        "wayland",
        "gdm",
        "gdm3",
        "sddm",
        "lightdm",
        "gnome-shell",
        "gnome-session",
        "gnome-control-center",
        "plasma-desktop",
        "plasma-workspace",
        "kwin",
        "pipewire",
        "wireplumber",
        "pulseaudio",
        "mutter",
        "cinnamon",
        "xfce4-session",
        "xfwm4",
        "ubuntu-desktop",
        "ubuntu-desktop-minimal",
        "ubuntu-minimal",
        "ubuntu-standard",
        "kubuntu-desktop",
        "xubuntu-desktop",
        "lubuntu-desktop",
        "ubuntu-mate-desktop",
        "linuxmint-desktop",
        "mint-meta-cinnamon",
        "task-gnome-desktop",
        "task-kde-desktop",
        "plasma-meta",
        "kde-plasma-desktop",
        "base",
        "base-files",
        "filesystem",
        "initramfs-tools",
        "dracut",
        "mkinitcpio",
        "snapd",
        "flatpak",
        "klyn",
    ];
    const PREFIXES: &[&str] = &[
        "linux-image",
        "linux-headers",
        "linux-modules",
        "linux-firmware",
        "kernel",
        "libc",
        "libsystemd",
        "systemd-",
        "grub-",
        "grub2-",
        "shim-",
        "xserver-xorg",
        "xorg-",
        "network-manager",
        "networkmanager-",
        "linux-generic",
        "linux-lts",
        "linux-zen",
    ];
    // Flatpak e Snap isolam o próprio aplicativo; só as bases de execução são protegidas.
    if app_id.starts_with("flatpak:") {
        return package.starts_with("org.freedesktop.platform")
            || package.starts_with("org.gnome.platform")
            || package.starts_with("org.kde.platform");
    }
    if app_id.starts_with("snap:") {
        return package == "snapd" || package == "bare" || package.starts_with("core");
    }
    let native = ["dpkg:", "rpm:", "pacman:"]
        .iter()
        .any(|p| app_id.starts_with(p));
    native && (EXACT.contains(&package) || PREFIXES.iter().any(|p| package.starts_with(p)))
}

/// Linux: executáveis do sistema (serviços, sessão gráfica, utilitários de administração).
fn is_protected_posix_image(path: &str) -> bool {
    const PROTECTED_PREFIXES: &[&str] = &[
        "/usr/sbin/",
        "/sbin/",
        "/usr/lib/systemd/",
        "/lib/systemd/",
        "/usr/libexec/",
        "/usr/lib/polkit",
        "/usr/lib/xorg/",
        "/usr/lib/udev/",
        "/usr/lib/NetworkManager/",
        "/usr/bin/Xorg",
        "/usr/bin/Xwayland",
        "/usr/bin/dbus-",
        "/usr/bin/gnome-shell",
        "/usr/bin/plasmashell",
        "/usr/bin/pipewire",
        "/usr/bin/wireplumber",
        "/usr/bin/gnome-session",
        "/usr/bin/sddm",
        "/usr/bin/polkit",
        "/usr/bin/klyn-",
    ];
    PROTECTED_PREFIXES.iter().any(|p| path.starts_with(p))
        // Rodando de uma árvore de sistema do Nix ou Snap base não é aplicativo do usuário.
        || path.starts_with("/snap/core")
        || path.starts_with("/proc/")
        // O executável apagado ou substituído aparece como `... (deleted)`; na dúvida, protege.
        || path.ends_with(" (deleted)")
}

impl Policy {
    /// O processo NÃO deve ser oferecido para encerrar: crítico pelo nome, o próprio Klyn, o shell,
    /// qualquer executável da pasta do Windows ou do Defender, e todo processo cujo caminho o
    /// sistema não revela (quase sempre é serviço, protegido ou elevado).
    pub fn is_protected_process(&self, pid: u32, image_name: &str, path: Option<&str>) -> bool {
        if matches!(self.check_process(pid, image_name), Verdict::Deny(_)) {
            return true;
        }
        let name = image_name.rsplit(['\\', '/']).next().unwrap_or(image_name);
        if name.eq_ignore_ascii_case("explorer.exe") {
            return true;
        }
        match path {
            Some(p) => is_protected_image_path(p),
            None => true,
        }
    }

    pub fn new(ctx: PolicyContext) -> Self {
        Self { ctx, home: None }
    }

    /// Informa a pasta pessoal real do usuário (Linux), quando não é `/home/<usuário>`.
    pub fn with_home(mut self, home: &str) -> Self {
        self.home = NormalizedPath::parse_posix(home)
            .ok()
            .map(|p| p.components().to_vec())
            .filter(|c| !c.is_empty());
        self
    }

    pub fn check(&self, operation: &Operation) -> Verdict {
        match operation {
            Operation::DeletePath { path } => self.check_path(path),
            Operation::SetServiceStartMode { name, mode } => self.check_service(name, *mode),
            Operation::EndProcess { pid, image_name } => self.check_process(*pid, image_name),
            // Reversível e sem lista de proteção própria; o plano ainda precisa ser aprovado.
            Operation::SetStartupItemEnabled { .. } => Verdict::Allow,
            Operation::UninstallApp {
                app_id,
                display_name,
            } => self.check_uninstall(app_id, display_name),
            // Não altera nada do usuário e o Windows apaga pontos antigos sozinho; a
            // descrição só precisa ser um texto simples e curto.
            Operation::CreateRestorePoint { description } => {
                let d = description.trim();
                if d.is_empty() || d.chars().count() > 200 || d.chars().any(char::is_control) {
                    Verdict::Deny(DenyReason::InvalidDescription)
                } else {
                    Verdict::Allow
                }
            }
        }
    }

    pub fn check_path(&self, raw: &str) -> Verdict {
        let path = match NormalizedPath::parse(raw) {
            Ok(p) => p,
            Err(e) => return Verdict::Deny(DenyReason::InvalidPath(e)),
        };
        let parts: Vec<&str> = path.components().iter().map(String::as_str).collect();
        if path.is_posix() {
            return self.check_posix(&parts);
        }
        let [first, rest @ ..] = parts.as_slice() else {
            return Verdict::Deny(DenyReason::VolumeRoot);
        };

        match *first {
            "windows" => {
                // Só o conteúdo de pastas temporárias listadas; nunca a própria pasta.
                match rest {
                    [dir, _, ..] if WINDOWS_CLEANABLE.contains(dir) => Verdict::Allow,
                    _ => Verdict::Deny(DenyReason::WindowsDirectory),
                }
            }
            "program files" | "program files (x86)" => Verdict::Deny(DenyReason::ProgramFiles),
            "programdata" => Verdict::Deny(DenyReason::ProgramData),
            "system volume information" => Verdict::Deny(DenyReason::SystemVolumeInformation),
            "$recycle.bin" => Verdict::Deny(DenyReason::RecycleBin),
            "recovery" | "boot" | "efi" | "bootmgr" | "pagefile.sys" | "hiberfil.sys"
            | "swapfile.sys" | "$windows.~bt" | "$windows.~ws" => {
                Verdict::Deny(DenyReason::BootOrSystemFile)
            }
            "users" => self.check_users(rest),
            _ => Verdict::Allow,
        }
    }

    /// Caminhos POSIX (Linux). Conservador: o que é do sistema nunca entra; do usuário só o
    /// conteúdo, e dados pessoais pedem confirmação reforçada.
    fn check_posix(&self, parts: &[&str]) -> Verdict {
        let [first, rest @ ..] = parts else {
            return Verdict::Deny(DenyReason::VolumeRoot);
        };
        let home: Vec<&str> = match &self.home {
            Some(h) => h.iter().map(String::as_str).collect(),
            None => vec!["home", self.ctx.current_user.as_str()],
        };
        if parts.len() >= home.len() && parts[..home.len()] == home[..] {
            return check_posix_home(&parts[home.len()..]);
        }
        match *first {
            "home" | "root" => {
                if parts.len() == 1 && *first == "home" {
                    Verdict::Deny(DenyReason::UsersDirectory)
                } else {
                    Verdict::Deny(DenyReason::OtherUserProfile)
                }
            }
            "bin" | "boot" | "dev" | "etc" | "lib" | "lib32" | "lib64" | "libx32"
            | "lost+found" | "proc" | "sbin" | "sys" | "usr" | "opt" | "snap" | "srv" | "nix"
            | "efi" => Verdict::Deny(DenyReason::SystemDirectory),
            "run" => match rest {
                // Mídias montadas do usuário: `/run/media/<usuário>/<volume>/...`.
                ["media", _, _, _, ..] => Verdict::Allow,
                _ => Verdict::Deny(DenyReason::SystemDirectory),
            },
            "var" => match rest {
                ["tmp", _, ..] => Verdict::Allow,
                ["cache", _, _, ..] => Verdict::Allow,
                ["log", "journal", _, _, ..] => Verdict::Allow,
                ["lib", "systemd", "coredump", _, ..] | ["crash", _, ..] => Verdict::Allow,
                _ => Verdict::Deny(DenyReason::SystemDirectory),
            },
            "tmp" => match rest {
                [_, ..] => Verdict::Allow,
                [] => Verdict::Deny(DenyReason::SystemDirectory),
            },
            "mnt" | "media" => match rest {
                [_, _, ..] => Verdict::Allow,
                _ => Verdict::Deny(DenyReason::VolumeRoot),
            },
            // Ponto de montagem ou pasta de topo desconhecida: só o conteúdo.
            _ => match rest {
                [] => Verdict::Deny(DenyReason::VolumeRoot),
                _ => Verdict::Allow,
            },
        }
    }

    fn check_users(&self, rest: &[&str]) -> Verdict {
        let [profile, inner @ ..] = rest else {
            return Verdict::Deny(DenyReason::UsersDirectory);
        };
        match *profile {
            "default" | "default user" | "all users" => {
                return Verdict::Deny(DenyReason::OtherUserProfile)
            }
            "public" => {
                return if inner.is_empty() {
                    Verdict::Deny(DenyReason::ProfileRoot)
                } else {
                    Verdict::RequireStrongConfirmation(ConfirmReason::SharedProfile)
                };
            }
            _ => {}
        }
        if *profile != self.ctx.current_user.to_lowercase() {
            return Verdict::Deny(DenyReason::OtherUserProfile);
        }
        let [top, below @ ..] = inner else {
            return Verdict::Deny(DenyReason::ProfileRoot);
        };
        if top.starts_with("ntuser.dat") {
            return Verdict::Deny(DenyReason::UserRegistryHive);
        }
        // `AppData` em si e suas subpastas diretas (Local, Roaming, LocalLow) não são apagáveis;
        // o conteúdo delas (ex.: Local\Temp) é.
        if *top == "appdata" {
            return match below {
                [] | [_] => Verdict::Deny(DenyReason::ProfileRoot),
                _ => Verdict::Allow,
            };
        }
        if USER_DATA_FOLDERS.contains(top) {
            return Verdict::RequireStrongConfirmation(ConfirmReason::UserDataFolder);
        }
        Verdict::Allow
    }

    /// Desinstalar nunca é desfeito pelo Klyn: sempre exige confirmação reforçada, e
    /// componentes de que o sistema ou o próprio Klyn dependem são recusados.
    fn check_uninstall(&self, app_id: &str, display_name: &str) -> Verdict {
        let well_formed = [
            "win32:", "msix:", "dpkg:", "rpm:", "pacman:", "flatpak:", "snap:",
        ]
        .iter()
        .any(|p| {
            app_id
                .strip_prefix(p)
                .is_some_and(|rest| !rest.trim().is_empty())
        });
        if !well_formed {
            return Verdict::Deny(DenyReason::InvalidAppId);
        }
        let name = display_name.trim().to_lowercase();
        let package = app_id.split_once(':').map_or("", |(_, p)| p).to_lowercase();
        if is_protected_linux_package(app_id, &package) {
            return Verdict::Deny(DenyReason::ProtectedApp);
        }
        if name.is_empty() || PROTECTED_APP_MARKERS.iter().any(|m| name.contains(m)) {
            return Verdict::Deny(DenyReason::ProtectedApp);
        }
        Verdict::RequireStrongConfirmation(ConfirmReason::UninstallApp)
    }

    fn check_service(&self, name: &str, mode: ServiceStartMode) -> Verdict {
        let _ = mode; // Qualquer mudança em serviço protegido é recusada, inclusive para "manual".
        let name = name.trim().to_lowercase();
        // Serviços por usuário têm sufixo `_xxxxx`; comparamos pelo nome base.
        let base = name.split('_').next().unwrap_or(&name);
        // `getty@tty1` e `user@1000` são instâncias de um modelo; o nome do modelo é o que vale.
        let template = name.split_once('@').map(|(t, _)| format!("{t}@"));
        if PROTECTED_SERVICES.contains(&name.as_str())
            || PROTECTED_SERVICES.contains(&base)
            || name.starts_with("systemd-")
            || name.starts_with("getty@")
            || template.is_some_and(|t| PROTECTED_SERVICES.contains(&t.as_str()))
        {
            Verdict::Deny(DenyReason::ProtectedService)
        } else {
            // Qualquer serviço fora da lista de protegidos é "desconhecido" para o Klyn.
            Verdict::RequireStrongConfirmation(ConfirmReason::UnknownService)
        }
    }

    pub(crate) fn check_process(&self, pid: u32, image_name: &str) -> Verdict {
        if pid == self.ctx.own_pid {
            return Verdict::Deny(DenyReason::OwnProcess);
        }
        // PID 0 (Idle) e 4 (System) existem em todo Windows.
        if pid == 0 || pid == 4 {
            return Verdict::Deny(DenyReason::CriticalProcess);
        }
        let name = image_name
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(image_name)
            .trim()
            .to_lowercase();
        if CRITICAL_PROCESSES.contains(&name.as_str()) {
            return Verdict::Deny(DenyReason::CriticalProcess);
        }
        if name == "explorer.exe" {
            return Verdict::RequireStrongConfirmation(ConfirmReason::ShellProcess);
        }
        Verdict::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "Ana".into(),
            own_pid: 4242,
        })
    }

    fn path(raw: &str) -> Verdict {
        policy().check_path(raw)
    }

    fn denied(raw: &str, why: DenyReason) {
        assert_eq!(path(raw), Verdict::Deny(why), "caminho: {raw}");
    }

    #[test]
    fn protects_windows_directory_in_every_disguise() {
        denied(r"C:\Windows", DenyReason::WindowsDirectory);
        denied(
            r"C:\Windows\System32\drivers\etc\hosts",
            DenyReason::WindowsDirectory,
        );
        denied(r"c:/windows/system32", DenyReason::WindowsDirectory);
        denied(r"C:\WINDOWS\SysWOW64", DenyReason::WindowsDirectory);
        denied(r"\\?\C:\Windows\System32", DenyReason::WindowsDirectory);
        denied(r"C:\Windows. \System32", DenyReason::WindowsDirectory);
        denied(
            r"C:\Users\Ana\..\..\Windows\System32\cmd.exe",
            DenyReason::WindowsDirectory,
        );
        denied(r"D:\Windows\System32", DenyReason::WindowsDirectory);
    }

    #[test]
    fn windows_temp_contents_are_cleanable_but_not_the_folder_itself() {
        assert_eq!(path(r"C:\Windows\Temp\algo.tmp"), Verdict::Allow);
        assert_eq!(path(r"C:\Windows\TEMP\sub\x.log"), Verdict::Allow);
        denied(r"C:\Windows\Temp", DenyReason::WindowsDirectory);
        denied(r"C:\Windows\Temp\..\System32", DenyReason::WindowsDirectory);
        denied(r"C:\Windows\Tempo\x", DenyReason::WindowsDirectory);
    }

    #[test]
    fn protects_program_folders_and_system_areas() {
        denied(r"C:\Program Files\App\app.exe", DenyReason::ProgramFiles);
        denied(r"C:\Program Files (x86)\App", DenyReason::ProgramFiles);
        denied(r"C:\ProgramData\Microsoft", DenyReason::ProgramData);
        denied(
            r"C:\System Volume Information",
            DenyReason::SystemVolumeInformation,
        );
        denied(r"C:\$Recycle.Bin\S-1-5\x", DenyReason::RecycleBin);
        denied(r"C:\pagefile.sys", DenyReason::BootOrSystemFile);
        denied(r"C:\Recovery", DenyReason::BootOrSystemFile);
        denied(r"C:\", DenyReason::VolumeRoot);
        denied(r"D:\", DenyReason::VolumeRoot);
    }

    #[test]
    fn short_names_unc_and_device_paths_are_refused_as_invalid() {
        denied(
            r"C:\PROGRA~1\App",
            DenyReason::InvalidPath(PathError::ShortName),
        );
        denied(
            r"\\servidor\share\x",
            DenyReason::InvalidPath(PathError::NetworkOrDevice),
        );
        denied(
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\Windows",
            DenyReason::InvalidPath(PathError::NetworkOrDevice),
        );
        denied(
            r"C:\a\b:stream",
            DenyReason::InvalidPath(PathError::InvalidComponent),
        );
        denied(
            r"relativo\arquivo",
            DenyReason::InvalidPath(PathError::NotAbsolute),
        );
        denied(r"C:\..\..", DenyReason::InvalidPath(PathError::EscapesRoot));
    }

    #[test]
    fn user_profiles() {
        // Outros usuários e pastas compartilhadas de perfil.
        denied(
            r"C:\Users\Bruno\Documents\x.txt",
            DenyReason::OtherUserProfile,
        );
        denied(r"C:\Users\Default\NTUSER.DAT", DenyReason::OtherUserProfile);
        denied(r"C:\Users\All Users\x", DenyReason::OtherUserProfile);
        denied(r"C:\Users", DenyReason::UsersDirectory);
        denied(r"C:\Users\Public", DenyReason::ProfileRoot);
        assert_eq!(
            path(r"C:\Users\Public\Documents\x"),
            Verdict::RequireStrongConfirmation(ConfirmReason::SharedProfile)
        );
        // Perfil próprio (maiúsculas não importam).
        denied(r"C:\Users\ana", DenyReason::ProfileRoot);
        denied(r"C:\Users\ANA\NTUSER.DAT", DenyReason::UserRegistryHive);
        denied(
            r"C:\Users\Ana\ntuser.dat.LOG1",
            DenyReason::UserRegistryHive,
        );
        denied(r"C:\Users\Ana\AppData", DenyReason::ProfileRoot);
        denied(r"C:\Users\Ana\AppData\Local", DenyReason::ProfileRoot);
        assert_eq!(
            path(r"C:\Users\Ana\AppData\Local\Temp\x.tmp"),
            Verdict::Allow
        );
        assert_eq!(
            path(r"C:\Users\Ana\Documents\relatorio.docx"),
            Verdict::RequireStrongConfirmation(ConfirmReason::UserDataFolder)
        );
        assert_eq!(
            path(r"C:\Users\Ana\Desktop\a.txt"),
            Verdict::RequireStrongConfirmation(ConfirmReason::UserDataFolder)
        );
        assert_eq!(path(r"C:\Users\Ana\.cache\x"), Verdict::Allow);
    }

    #[test]
    fn ordinary_paths_are_allowed() {
        assert_eq!(path(r"D:\Jogos\Antigo\cache.bin"), Verdict::Allow);
        assert_eq!(path(r"C:\Temp\x.tmp"), Verdict::Allow);
    }

    fn service(name: &str) -> Verdict {
        policy().check(&Operation::SetServiceStartMode {
            name: name.into(),
            mode: ServiceStartMode::Disabled,
        })
    }

    #[test]
    fn protected_services_cannot_be_changed_in_any_case_or_mode() {
        for name in [
            "RpcSs",
            "WinDefend",
            "EventLog",
            "  BFE ",
            "CryptSvc",
            "wuauserv",
        ] {
            assert_eq!(
                service(name),
                Verdict::Deny(DenyReason::ProtectedService),
                "{name}"
            );
        }
        // Serviço por usuário: nome base protegido com sufixo.
        assert_eq!(
            service("CDPUserSvc_3f2a1"),
            Verdict::RequireStrongConfirmation(ConfirmReason::UnknownService)
        );
        assert_eq!(
            service("UserManager_1a2b"),
            Verdict::Deny(DenyReason::ProtectedService)
        );
        let manual = policy().check(&Operation::SetServiceStartMode {
            name: "rpcss".into(),
            mode: ServiceStartMode::Manual,
        });
        assert_eq!(manual, Verdict::Deny(DenyReason::ProtectedService));
    }

    #[test]
    fn unknown_services_need_strong_confirmation() {
        assert_eq!(
            service("ServicoDeTerceiros"),
            Verdict::RequireStrongConfirmation(ConfirmReason::UnknownService)
        );
    }

    #[test]
    fn protects_by_path_not_only_by_name() {
        let p = policy();
        for path in [
            r"C:\Windows\System32\RuntimeBroker.exe",
            r"c:/windows/syswow64/foo.exe",
            r"D:\WINDOWS\SystemApps\X\x.exe",
            r"C:\Windows\explorer.exe",
            r"C:\ProgramData\Microsoft\Windows Defender\Platform\4.18\MsMpEng.exe",
            r"\\?\C:\Windows\System32\svchost.exe",
            "sem-unidade.exe",
        ] {
            assert!(is_protected_image_path(path), "{path}");
        }
        for path in [
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Users\Ana\AppData\Local\Discord\app.exe",
            r"C:\Windows\System32\notepad.exe",
        ] {
            assert!(!is_protected_image_path(path), "{path}");
        }
        assert!(
            p.is_protected_process(900, "foo.exe", None),
            "sem caminho = protegido"
        );
        assert!(p.is_protected_process(900, "explorer.exe", Some(r"C:\Apps\explorer.exe")));
        assert!(
            p.is_protected_process(4242, "x.exe", Some(r"C:\Apps\x.exe")),
            "o próprio Klyn"
        );
        assert!(!p.is_protected_process(900, "chrome.exe", Some(r"C:\Apps\chrome.exe")));
    }

    fn end(pid: u32, name: &str) -> Verdict {
        policy().check(&Operation::EndProcess {
            pid,
            image_name: name.into(),
        })
    }

    #[test]
    fn critical_and_own_processes_cannot_be_ended() {
        assert_eq!(
            end(4242, "qualquer.exe"),
            Verdict::Deny(DenyReason::OwnProcess)
        );
        assert_eq!(end(0, "x"), Verdict::Deny(DenyReason::CriticalProcess));
        assert_eq!(end(4, "System"), Verdict::Deny(DenyReason::CriticalProcess));
        for name in [
            "lsass.exe",
            "CSRSS.EXE",
            r"C:\Windows\System32\svchost.exe",
            "winlogon.exe",
            "MsMpEng.exe",
        ] {
            assert_eq!(
                end(1000, name),
                Verdict::Deny(DenyReason::CriticalProcess),
                "{name}"
            );
        }
        assert_eq!(
            end(1000, "klyn-helper.exe"),
            Verdict::Deny(DenyReason::CriticalProcess)
        );
    }

    #[test]
    fn explorer_needs_strong_confirmation_and_normal_apps_are_allowed() {
        assert_eq!(
            end(1000, "explorer.exe"),
            Verdict::RequireStrongConfirmation(ConfirmReason::ShellProcess)
        );
        assert_eq!(end(1000, "chrome.exe"), Verdict::Allow);
    }

    fn uninstall(id: &str, name: &str) -> Verdict {
        policy().check(&Operation::UninstallApp {
            app_id: id.into(),
            display_name: name.into(),
        })
    }

    #[test]
    fn uninstall_always_needs_strong_confirmation() {
        assert_eq!(
            uninstall("win32:lm|Foo", "Foo Editor"),
            Verdict::RequireStrongConfirmation(ConfirmReason::UninstallApp)
        );
        assert_eq!(
            uninstall("msix:Foo_1.0_x64__abc", "Foo"),
            Verdict::RequireStrongConfirmation(ConfirmReason::UninstallApp)
        );
    }

    #[test]
    fn uninstall_refuses_protected_and_malformed() {
        assert_eq!(
            uninstall(
                "win32:lm|VC",
                "Microsoft Visual C++ 2015-2022 Redistributable (x64)"
            ),
            Verdict::Deny(DenyReason::ProtectedApp)
        );
        assert_eq!(
            uninstall("win32:lm|Klyn", "Klyn"),
            Verdict::Deny(DenyReason::ProtectedApp)
        );
        assert_eq!(
            uninstall("x", "Foo"),
            Verdict::Deny(DenyReason::InvalidAppId)
        );
        assert_eq!(
            uninstall("win32:", "Foo"),
            Verdict::Deny(DenyReason::InvalidAppId)
        );
        assert_eq!(
            uninstall("win32:lm|Foo", "  "),
            Verdict::Deny(DenyReason::ProtectedApp)
        );
    }

    #[test]
    fn restore_point_needs_a_plain_short_description() {
        let check = |d: &str| {
            policy().check(&Operation::CreateRestorePoint {
                description: d.into(),
            })
        };
        assert_eq!(check("Klyn: antes de alterar serviço"), Verdict::Allow);
        assert_eq!(check("  "), Verdict::Deny(DenyReason::InvalidDescription));
        assert_eq!(check("a\nb"), Verdict::Deny(DenyReason::InvalidDescription));
        assert_eq!(
            check(&"x".repeat(201)),
            Verdict::Deny(DenyReason::InvalidDescription)
        );
    }

    #[test]
    fn startup_item_changes_are_allowed() {
        let v = policy().check(&Operation::SetStartupItemEnabled {
            item_id: "run:Foo".into(),
            enabled: false,
        });
        assert_eq!(v, Verdict::Allow);
    }

    #[cfg(unix)]
    mod posix {
        use super::*;

        fn lp() -> Policy {
            Policy::new(PolicyContext {
                current_user: "ana".into(),
                own_pid: 4242,
            })
        }
        fn v(raw: &str) -> Verdict {
            lp().check_path(raw)
        }

        #[test]
        fn system_directories_are_never_touched() {
            for p in [
                "/",
                "/etc/passwd",
                "/usr/share/applications/x.desktop",
                "/boot/vmlinuz",
                "/dev/null",
                "/proc/1",
                "/sys/class",
                "/bin/ls",
                "/lib/x",
                "/opt/app",
                "/usr/../etc/shadow",
                "/home/ana/../../etc/shadow",
                "/var/lib/dpkg/status",
                "/var/cache",
                "/run/user/1000/x",
                "/snap/core",
                "/srv/www",
            ] {
                assert!(matches!(v(p), Verdict::Deny(_)), "{p}: {:?}", v(p));
            }
        }

        #[test]
        fn caches_and_temp_contents_are_cleanable_but_not_the_folders() {
            assert_eq!(v("/var/cache/apt/archives/x.deb"), Verdict::Allow);
            assert_eq!(v("/var/tmp/x"), Verdict::Allow);
            assert_eq!(v("/tmp/x"), Verdict::Allow);
            assert_eq!(v("/var/log/journal/abc/system@1.journal"), Verdict::Allow);
            assert!(matches!(v("/tmp"), Verdict::Deny(_)));
            assert!(matches!(v("/var/tmp"), Verdict::Deny(_)));
            assert!(matches!(v("/var/log/syslog"), Verdict::Deny(_)));
        }

        #[test]
        fn own_home_allows_contents_only() {
            assert_eq!(v("/home/ana/.cache/mozilla/x"), Verdict::Allow);
            assert_eq!(v("/home/ana/.local/share/Trash/files/x"), Verdict::Allow);
            assert_eq!(v("/home/ana/projeto/build"), Verdict::Allow);
            for p in [
                "/home",
                "/home/ana",
                "/home/ana/.cache",
                "/home/ana/.bashrc",
                "/home/ana/.config",
                "/home/ana/.local/share",
            ] {
                assert!(matches!(v(p), Verdict::Deny(_)), "{p}");
            }
        }

        #[test]
        fn secrets_and_other_users_are_denied() {
            assert_eq!(
                v("/home/ana/.ssh/id_ed25519"),
                Verdict::Deny(DenyReason::UserSecrets)
            );
            assert_eq!(
                v("/home/ana/.gnupg"),
                Verdict::Deny(DenyReason::UserSecrets)
            );
            assert_eq!(
                v("/home/ana/.local/share/keyrings/login.keyring"),
                Verdict::Deny(DenyReason::UserSecrets)
            );
            assert_eq!(
                v("/home/bia/x"),
                Verdict::Deny(DenyReason::OtherUserProfile)
            );
            assert_eq!(v("/root/x"), Verdict::Deny(DenyReason::OtherUserProfile));
        }

        #[test]
        fn personal_folders_need_strong_confirmation() {
            for p in [
                "/home/ana/Documents/a.txt",
                "/home/ana/Downloads",
                "/home/ana/Imagens/f.jpg",
            ] {
                assert_eq!(
                    v(p),
                    Verdict::RequireStrongConfirmation(ConfirmReason::UserDataFolder),
                    "{p}"
                );
            }
        }

        #[test]
        fn custom_home_is_honoured() {
            let p = lp().with_home("/var/home/ana");
            assert_eq!(p.check_path("/var/home/ana/.cache/x"), Verdict::Allow);
            assert!(matches!(
                p.check_path("/var/home/ana/.ssh/x"),
                Verdict::Deny(_)
            ));
            assert!(matches!(p.check_path("/var/home/ana"), Verdict::Deny(_)));
            assert_eq!(
                lp().with_home("/root").check_path("/root/.cache/x"),
                Verdict::Allow
            );
        }

        #[test]
        fn mounts_need_a_folder_inside_the_volume() {
            assert!(matches!(v("/mnt/dados"), Verdict::Deny(_)));
            assert_eq!(v("/mnt/dados/lixo"), Verdict::Allow);
            assert_eq!(v("/run/media/ana/USB/x"), Verdict::Allow);
            assert!(matches!(v("/run/media/ana/USB"), Verdict::Deny(_)));
        }
    }

    #[test]
    fn linux_services_packages_and_processes_are_protected() {
        let p = policy();
        for name in [
            "systemd-logind",
            "dbus",
            "getty@tty1",
            "NetworkManager",
            "sshd",
            "user@1000",
            "gdm3",
        ] {
            assert_eq!(
                p.check(&Operation::SetServiceStartMode {
                    name: name.into(),
                    mode: ServiceStartMode::Disabled
                }),
                Verdict::Deny(DenyReason::ProtectedService),
                "{name}"
            );
        }
        assert_eq!(
            p.check(&Operation::SetServiceStartMode {
                name: "cups".into(),
                mode: ServiceStartMode::Manual
            }),
            Verdict::RequireStrongConfirmation(ConfirmReason::UnknownService)
        );
        for (id, name) in [
            ("dpkg:systemd", "systemd"),
            ("dpkg:linux-image-6.1.0", "x"),
            ("pacman:xorg-server", "X"),
            ("rpm:glibc", "g"),
            ("dpkg:ubuntu-desktop", "u"),
            ("flatpak:org.freedesktop.Platform.GL.default", "GL"),
        ] {
            assert_eq!(
                p.check(&Operation::UninstallApp {
                    app_id: id.into(),
                    display_name: name.into()
                }),
                Verdict::Deny(DenyReason::ProtectedApp),
                "{id}"
            );
        }
        assert_eq!(
            p.check(&Operation::UninstallApp {
                app_id: "dpkg:vlc".into(),
                display_name: "VLC".into()
            }),
            Verdict::RequireStrongConfirmation(ConfirmReason::UninstallApp)
        );
        assert_eq!(
            p.check(&Operation::UninstallApp {
                app_id: "snap:spotify".into(),
                display_name: "Spotify".into()
            }),
            Verdict::RequireStrongConfirmation(ConfirmReason::UninstallApp)
        );
        assert_eq!(
            p.check(&Operation::UninstallApp {
                app_id: "tipo:x".into(),
                display_name: "x".into()
            }),
            Verdict::Deny(DenyReason::InvalidAppId)
        );
        assert!(matches!(
            p.check(&Operation::EndProcess {
                pid: 10,
                image_name: "systemd".into()
            }),
            Verdict::Deny(DenyReason::CriticalProcess)
        ));
        assert!(is_protected_image_path("/usr/sbin/cron"));
        assert!(is_protected_image_path("/usr/lib/systemd/systemd-journald"));
        assert!(!is_protected_image_path("/usr/bin/firefox"));
        assert!(!is_protected_image_path("/home/ana/app/run"));
    }
}

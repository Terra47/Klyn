//! Políticas de segurança centrais (seção 10 do guia). Toda operação que altera o sistema passa
//! por aqui antes de virar um plano aprovado, e o auxiliar elevado repete a verificação.
//!
//! As listas abaixo são o **rascunho inicial** da Fase 3 e precisam de revisão do Terra antes do
//! portão. Elas são deliberadamente conservadoras: na dúvida, recusa ou exige confirmação reforçada.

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
/// usam. Lista inicial, a ser revisada pela Terra junto com as demais listas de proteção.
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
        Self { ctx }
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
        let well_formed = ["win32:", "msix:"].iter().any(|p| {
            app_id
                .strip_prefix(p)
                .is_some_and(|rest| !rest.trim().is_empty())
        });
        if !well_formed {
            return Verdict::Deny(DenyReason::InvalidAppId);
        }
        let name = display_name.trim().to_lowercase();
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
        if PROTECTED_SERVICES.contains(&name.as_str()) || PROTECTED_SERVICES.contains(&base) {
            Verdict::Deny(DenyReason::ProtectedService)
        } else {
            // Qualquer serviço fora da lista de protegidos é "desconhecido" para o Klyn.
            Verdict::RequireStrongConfirmation(ConfirmReason::UnknownService)
        }
    }

    fn check_process(&self, pid: u32, image_name: &str) -> Verdict {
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
}

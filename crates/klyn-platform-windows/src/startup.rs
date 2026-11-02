//! Itens de inicialização: chaves Run e pastas Startup. O estado ligado/desligado vem de
//! `StartupApproved`, o mesmo lugar que o Gerenciador de Tarefas usa.

use crate::registry::{Key, Root, View};
use klyn_platform::model::{StartupItem, StartupSource};
use klyn_platform::StartupRegistry;
use std::path::PathBuf;

const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_RUN: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const APPROVED_FOLDER: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

#[derive(Debug, Default)]
pub struct WindowsStartup;

/// Bit 0 do primeiro byte: 0 = habilitado (0x02/0x06), 1 = desabilitado (0x03/0x07).
fn is_enabled(approved: &Option<Key>, name: &str) -> bool {
    approved
        .as_ref()
        .and_then(|k| k.binary(name))
        .and_then(|b| b.first().copied())
        .map(|first| first & 1 == 0)
        .unwrap_or(true)
}

fn run_keys(root: Root, source: StartupSource, out: &mut Vec<StartupItem>) {
    let Some(key) = Key::open(root, RUN, View::Default) else {
        return;
    };
    let approved = Key::open(root, APPROVED_RUN, View::Default);
    for name in key.value_names() {
        let Some(command) = key.string(&name) else {
            continue;
        };
        out.push(StartupItem {
            id: format!("{}:{name}", source_tag(source)),
            enabled: is_enabled(&approved, &name),
            name,
            command,
            source,
        });
    }
}

fn source_tag(source: StartupSource) -> &'static str {
    match source {
        StartupSource::RunKeyUser => "hkcu-run",
        StartupSource::RunKeyMachine => "hklm-run",
        StartupSource::StartupFolderUser => "startup-user",
        StartupSource::StartupFolderAll => "startup-all",
        StartupSource::ScheduledTask => "task",
    }
}

fn folder_items(
    dir: Option<PathBuf>,
    root: Root,
    source: StartupSource,
    out: &mut Vec<StartupItem>,
) {
    let Some(dir) = dir else { return };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let approved = Key::open(root, APPROVED_FOLDER, View::Default);
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        out.push(StartupItem {
            id: format!("{}:{name}", source_tag(source)),
            enabled: is_enabled(&approved, &name),
            command: entry.path().to_string_lossy().into_owned(),
            name,
            source,
        });
    }
}

impl StartupRegistry for WindowsStartup {
    fn startup_items(&self) -> klyn_platform::Result<Vec<StartupItem>> {
        let mut items = Vec::new();
        run_keys(Root::CurrentUser, StartupSource::RunKeyUser, &mut items);
        run_keys(Root::LocalMachine, StartupSource::RunKeyMachine, &mut items);

        let user_dir = std::env::var_os("APPDATA")
            .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs\Startup"));
        let all_dir = std::env::var_os("ProgramData")
            .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs\StartUp"));
        folder_items(
            user_dir,
            Root::CurrentUser,
            StartupSource::StartupFolderUser,
            &mut items,
        );
        folder_items(
            all_dir,
            Root::LocalMachine,
            StartupSource::StartupFolderAll,
            &mut items,
        );
        items.extend(crate::tasks::startup_tasks());
        Ok(items)
    }
}

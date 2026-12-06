//! Itens de inicialização: chaves Run e pastas Startup. O estado ligado/desligado vem de
//! `StartupApproved`, o mesmo lugar que o Gerenciador de Tarefas usa.

use crate::registry::{set_binary_hkcu, Key, Root, View};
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

/// Ativa ou desativa um item de inicialização do USUÁRIO (Run em HKCU e pasta Startup do
/// usuário), pelo mesmo `StartupApproved` que o Gerenciador de Tarefas usa. Itens de todos os
/// usuários (HKLM, pasta comum) e tarefas do Agendador não são tratados aqui.
/// O item precisa ainda existir na origem; se sumiu, nada é gravado.
pub fn set_startup_enabled(item_id: &str, enabled: bool) -> klyn_core::plan::ItemStatus {
    use klyn_core::plan::{FailureKind, ItemStatus};
    let fail = |kind, detail: &str| ItemStatus::Failed {
        kind,
        detail: Some(detail.to_owned()),
    };
    let Some((tag, name)) = item_id.split_once(':') else {
        return fail(FailureKind::Other, "identificador inválido");
    };
    if name.is_empty() || name.contains(['\\', '/']) {
        return fail(FailureKind::PolicyDenied, "nome de item inválido");
    }
    let (approved_path, exists) = match tag {
        "hkcu-run" => (
            APPROVED_RUN,
            Key::open(Root::CurrentUser, RUN, View::Default)
                .is_some_and(|k| k.string(name).is_some()),
        ),
        "startup-user" => (
            APPROVED_FOLDER,
            std::env::var_os("APPDATA")
                .map(|p| {
                    PathBuf::from(p)
                        .join(r"Microsoft\Windows\Start Menu\Programs\Startup")
                        .join(name)
                })
                .is_some_and(|p| p.exists()),
        ),
        _ => {
            return fail(
                FailureKind::PolicyDenied,
                "este tipo de item ainda não pode ser alterado",
            )
        }
    };
    if !exists {
        return ItemStatus::Skipped;
    }
    // 12 bytes: 0x02 = ativado; 0x03 + FILETIME da desativação = desativado.
    let mut data = [0u8; 12];
    if enabled {
        data[0] = 0x02;
    } else {
        data[0] = 0x03;
        let ft = filetime_now().to_le_bytes();
        data[4..12].copy_from_slice(&ft);
    }
    match set_binary_hkcu(approved_path, name, &data) {
        Ok(()) => ItemStatus::Succeeded,
        Err(e) => fail(FailureKind::Other, &e),
    }
}

/// Agora, em unidades de 100 ns desde 1601 (FILETIME).
fn filetime_now() -> u64 {
    const UNIX_TO_FILETIME_100NS: u64 = 116_444_736_000_000_000;
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| UNIX_TO_FILETIME_100NS + (d.as_nanos() / 100) as u64)
        .unwrap_or(0)
}

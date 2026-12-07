//! Tarefas do Agendador de Tarefas disparadas no logon ou na inicialização do Windows.
//! Somente leitura, via COM (`ITaskService`). Cada falha por tarefa é ignorada: o usuário
//! pode não ter permissão de ler todas, e isso não deve esconder as demais.

use klyn_platform::model::{StartupItem, StartupSource};
use windows::core::{Interface, BSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ITaskFolder, ITaskService, TaskScheduler, TASK_ACTION_EXEC, TASK_ACTION_TYPE,
    TASK_ENUM_HIDDEN, TASK_TRIGGER_BOOT, TASK_TRIGGER_LOGON, TASK_TRIGGER_TYPE2,
};
use windows::Win32::System::Variant::VARIANT;

/// Profundidade máxima de pastas, contra ciclos ou árvores absurdas.
const MAX_DEPTH: u32 = 8;

struct ComGuard;

impl ComGuard {
    fn new() -> Option<Self> {
        // SAFETY: inicializa COM na thread atual; o par CoUninitialize está em Drop.
        // S_FALSE (já inicializado) também exige o par, e `is_ok` cobre ambos.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .is_ok()
            .then_some(Self)
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        // SAFETY: chamado uma vez para cada CoInitializeEx bem-sucedido nesta thread.
        unsafe { CoUninitialize() };
    }
}

fn triggers_at_startup(
    task: &windows::Win32::System::TaskScheduler::IRegisteredTask,
) -> Option<bool> {
    // SAFETY: chamadas COM em objetos válidos obtidos do serviço; parâmetros de saída locais.
    unsafe {
        let def = task.Definition().ok()?;
        let triggers = def.Triggers().ok()?;
        let mut count = 0;
        triggers.Count(&mut count).ok()?;
        for i in 1..=count {
            let Ok(trigger) = triggers.get_Item(i) else {
                continue;
            };
            let mut kind = TASK_TRIGGER_TYPE2::default();
            if trigger.Type(&mut kind).is_err() {
                continue;
            }
            if kind == TASK_TRIGGER_LOGON || kind == TASK_TRIGGER_BOOT {
                return Some(true);
            }
        }
        Some(false)
    }
}

fn command_of(task: &windows::Win32::System::TaskScheduler::IRegisteredTask) -> Option<String> {
    // SAFETY: igual a `triggers_at_startup`.
    unsafe {
        let def = task.Definition().ok()?;
        let actions = def.Actions().ok()?;
        let mut count = 0;
        actions.Count(&mut count).ok()?;
        for i in 1..=count {
            let Ok(action) = actions.get_Item(i) else {
                continue;
            };
            let mut kind = TASK_ACTION_TYPE::default();
            action.Type(&mut kind).ok()?;
            if kind != TASK_ACTION_EXEC {
                continue;
            }
            let exec: IExecAction = action.cast().ok()?;
            let mut path = BSTR::new();
            exec.Path(&mut path).ok()?;
            let mut args = BSTR::new();
            let _ = exec.Arguments(&mut args);
            let (path, args) = (path.to_string(), args.to_string());
            return Some(if args.is_empty() {
                path
            } else {
                format!("{path} {args}")
            });
        }
        None
    }
}

fn walk(folder: &ITaskFolder, depth: u32, out: &mut Vec<StartupItem>) {
    // SAFETY: igual a `triggers_at_startup`; as coleções pertencem à pasta e são liberadas
    // pelo Drop dos wrappers.
    unsafe {
        if let Ok(tasks) = folder.GetTasks(TASK_ENUM_HIDDEN.0) {
            let count = tasks.Count().unwrap_or(0);
            for i in 1..=count {
                let Ok(task) = tasks.get_Item(&VARIANT::from(i)) else {
                    continue;
                };
                if triggers_at_startup(&task) != Some(true) {
                    continue;
                }
                let (Ok(name), Ok(path)) = (task.Name(), task.Path()) else {
                    continue;
                };
                out.push(StartupItem {
                    id: format!("task:{path}"),
                    name: name.to_string(),
                    command: command_of(&task).unwrap_or_default(),
                    source: StartupSource::ScheduledTask,
                    enabled: task.Enabled().map(|b| b.as_bool()).unwrap_or(true),
                    publisher: None,
                    signature: klyn_platform::model::SignatureStatus::Unknown,
                });
            }
        }
        if depth >= MAX_DEPTH {
            return;
        }
        if let Ok(subs) = folder.GetFolders(0) {
            let count = subs.Count().unwrap_or(0);
            for i in 1..=count {
                if let Ok(sub) = subs.get_Item(&VARIANT::from(i)) {
                    walk(&sub, depth + 1, out);
                }
            }
        }
    }
}

/// Lista tarefas de logon/boot. Retorna vazio se o serviço não puder ser aberto.
pub fn startup_tasks() -> Vec<StartupItem> {
    // Thread própria: COM tem afinidade de thread e não queremos mexer na do chamador.
    std::thread::spawn(|| {
        let _lock = crate::com::lock();
        let mut out = Vec::new();
        let Some(_com) = ComGuard::new() else {
            return out;
        };
        // SAFETY: instancia o serviço in-process e conecta ao Agendador local.
        unsafe {
            let Ok(service) =
                CoCreateInstance::<_, ITaskService>(&TaskScheduler, None, CLSCTX_INPROC_SERVER)
            else {
                return out;
            };
            let empty = VARIANT::default();
            if service.Connect(&empty, &empty, &empty, &empty).is_err() {
                return out;
            }
            if let Ok(root) = service.GetFolder(&BSTR::from("\\")) {
                walk(&root, 0, &mut out);
            }
        }
        out
    })
    .join()
    .unwrap_or_default()
}

/// Tarefas da Microsoft/Windows não são alteradas pelo Klyn: são parte do sistema.
fn is_system_task(path: &str) -> bool {
    let p = path.trim_start_matches('\\').to_ascii_lowercase();
    p.starts_with("microsoft\\")
}

/// Liga ou desliga uma tarefa de logon/boot do Agendador (`task:\Pasta\Nome` do item). Recusa
/// tarefas da Microsoft e tarefas que não são mais de inicialização. Sem administrador, o
/// Windows pode negar: o resultado é `AccessDenied`, e o chamador decide pedir elevação.
pub fn set_task_enabled(item_id: &str, enabled: bool) -> klyn_core::plan::ItemStatus {
    use klyn_core::plan::{FailureKind, ItemStatus};
    let fail = |kind, detail: &str| ItemStatus::Failed {
        kind,
        detail: Some(detail.to_owned()),
    };
    let Some(path) = item_id.strip_prefix("task:") else {
        return fail(FailureKind::PolicyDenied, "não é uma tarefa do Agendador");
    };
    if path.is_empty() || path.len() > 512 || path.chars().any(char::is_control) {
        return fail(FailureKind::PolicyDenied, "caminho de tarefa inválido");
    }
    if is_system_task(path) {
        return fail(
            FailureKind::PolicyDenied,
            "tarefas da Microsoft fazem parte do Windows e não são alteradas",
        );
    }
    let path = path.to_owned();
    std::thread::spawn(move || {
        let _lock = crate::com::lock();
        let Some(_com) = ComGuard::new() else {
            return fail(FailureKind::Other, "COM indisponível");
        };
        // SAFETY: chamadas COM em objetos válidos; parâmetros locais.
        unsafe {
            let Ok(service) =
                CoCreateInstance::<_, ITaskService>(&TaskScheduler, None, CLSCTX_INPROC_SERVER)
            else {
                return fail(FailureKind::Other, "Agendador indisponível");
            };
            let empty = VARIANT::default();
            if service.Connect(&empty, &empty, &empty, &empty).is_err() {
                return fail(FailureKind::Other, "não foi possível conectar ao Agendador");
            }
            let Ok(root) = service.GetFolder(&BSTR::from("\\")) else {
                return fail(FailureKind::Other, "pasta raiz do Agendador indisponível");
            };
            let Ok(task) = root.GetTask(&BSTR::from(path.as_str())) else {
                return ItemStatus::Skipped;
            };
            if triggers_at_startup(&task) != Some(true) {
                return fail(
                    FailureKind::TargetChanged,
                    "a tarefa não é mais de inicialização; nada foi alterado",
                );
            }
            match task.SetEnabled(windows::Win32::Foundation::VARIANT_BOOL::from(enabled)) {
                Ok(()) => ItemStatus::Succeeded,
                Err(e) if e.code() == windows::Win32::Foundation::E_ACCESSDENIED => {
                    fail(FailureKind::AccessDenied, "o Windows negou a alteração")
                }
                Err(e) => fail(FailureKind::Other, &format!("SetEnabled falhou: {e}")),
            }
        }
    })
    .join()
    .unwrap_or_else(|_| fail(FailureKind::Other, "falha interna ao alterar a tarefa"))
}

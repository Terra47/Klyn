//! Executa itens já revalidados. `DeletePath` (por handle, sem seguir reparse points), `SetServiceStartMode`,
//! `SetStartupItemEnabled` e `CreateRestorePoint`.
//! As demais operações ainda não têm executor elevado e devolvem falha explícita: nunca sucesso
//! simulado.

use klyn_core::plan::{FailureKind, ItemStatus, Operation, PlanItem};
use klyn_core::policy::Policy;
use klyn_elevation::ItemExecutor;
use klyn_platform_windows::{
    create_restore_point_safely, delete_path_safely, set_machine_startup_enabled,
    set_service_start_mode_safely,
};

pub struct WindowsExecutor {
    pub policy: Policy,
}

impl ItemExecutor for WindowsExecutor {
    fn execute(&self, item: &PlanItem) -> ItemStatus {
        match &item.operation {
            Operation::DeletePath { path } => delete_path_safely(path, &self.policy),
            Operation::SetStartupItemEnabled { item_id, enabled } => {
                set_machine_startup_enabled(item_id, *enabled)
            }
            Operation::SetServiceStartMode { name, mode } => {
                set_service_start_mode_safely(name, *mode, &self.policy)
            }
            Operation::CreateRestorePoint { description } => {
                create_restore_point_safely(description, &self.policy)
            }
            other => ItemStatus::Failed {
                kind: FailureKind::Other,
                detail: Some(format!(
                    "operação {} ainda não é executada pelo auxiliar elevado",
                    other.kind()
                )),
            },
        }
    }
}

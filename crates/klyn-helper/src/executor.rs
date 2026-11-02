//! Executa itens já revalidados. Hoje só `DeletePath` (por handle, sem seguir reparse points).
//! As demais operações ainda não têm executor elevado e devolvem falha explícita: nunca sucesso
//! simulado.

use klyn_core::plan::{FailureKind, ItemStatus, Operation, PlanItem};
use klyn_core::policy::Policy;
use klyn_elevation::ItemExecutor;
use klyn_platform_windows::delete_path_safely;

pub struct WindowsExecutor {
    pub policy: Policy,
}

impl ItemExecutor for WindowsExecutor {
    fn execute(&self, item: &PlanItem) -> ItemStatus {
        match &item.operation {
            Operation::DeletePath { path } => delete_path_safely(path, &self.policy),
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

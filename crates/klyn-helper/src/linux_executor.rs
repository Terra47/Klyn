//! Executa, como root, itens já revalidados pelo núcleo: apagar em pastas de cache do sistema,
//! mudar o início de serviços do systemd e remover pacotes. Nada além disso.

use klyn_core::plan::{FailureKind, ItemStatus, Operation, PlanItem};
use klyn_core::policy::Policy;
use klyn_elevation::ItemExecutor;
use klyn_platform_linux::admin;

pub struct LinuxExecutor {
    pub policy: Policy,
}

impl ItemExecutor for LinuxExecutor {
    fn execute(&self, item: &PlanItem) -> ItemStatus {
        match &item.operation {
            Operation::DeletePath { path } => admin::delete_system_path(path, &self.policy),
            Operation::SetServiceStartMode { name, mode } => admin::set_service_mode(name, *mode),
            Operation::UninstallApp { app_id, .. } => admin::remove_package(app_id),
            other => ItemStatus::Failed {
                kind: FailureKind::Other,
                detail: Some(format!(
                    "operação {} não é executada pelo auxiliar elevado no Linux",
                    other.kind()
                )),
            },
        }
    }
}

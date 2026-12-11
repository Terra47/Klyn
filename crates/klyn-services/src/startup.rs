//! Ativar/desativar itens de inicialização: monta o plano a partir da lista atual (o item
//! precisa existir e ser de um tipo que o Klyn sabe alterar sem administrador), aprova pela
//! política e executa por um executor do sistema. O que fica registrado é o chamador quem grava.

use crate::{PlanIds, ServiceError};
use klyn_core::plan::{
    ApprovedPlan, ItemOutcome, ItemStatus, Operation, Plan, PlanItem, PlanResult,
};
use klyn_core::policy::Policy;
use klyn_platform::model::{StartupItem, StartupSource};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("item de inicialização não encontrado")]
    NotFound,
    #[error("este tipo de item ainda não pode ser alterado pelo Klyn")]
    NotSupported,
    #[error("o item já está nesse estado")]
    AlreadyInState,
    #[error(transparent)]
    Service(#[from] ServiceError),
}

/// Itens que o Klyn sabe ativar/desativar: os do usuário (sem administrador) e os de todos os
/// usuários (pelo auxiliar elevado) e as tarefas de logon/boot do Agendador (sem administrador
/// quando o Windows deixa; se negar, o chamador pede elevação). Tarefas da Microsoft são
/// recusadas pelo executor.
pub fn supported(source: StartupSource) -> bool {
    matches!(
        source,
        StartupSource::RunKeyUser
            | StartupSource::StartupFolderUser
            | StartupSource::RunKeyMachine
            | StartupSource::StartupFolderAll
            | StartupSource::ScheduledTask
            | StartupSource::XdgAutostartUser
            | StartupSource::XdgAutostartAll
            | StartupSource::SystemdUser
    )
}

/// O item é de todos os usuários e só muda com administrador (auxiliar elevado).
pub fn needs_admin(source: StartupSource) -> bool {
    matches!(
        source,
        StartupSource::RunKeyMachine | StartupSource::StartupFolderAll
    )
}

pub fn plan_set_enabled(
    ids: &PlanIds,
    items: &[StartupItem],
    item_id: &str,
    enabled: bool,
) -> Result<Plan, StartupError> {
    let item = items
        .iter()
        .find(|i| i.id == item_id)
        .ok_or(StartupError::NotFound)?;
    if !supported(item.source) {
        return Err(StartupError::NotSupported);
    }
    if item.enabled == enabled {
        return Err(StartupError::AlreadyInState);
    }
    let plan = Plan::new(
        ids.next(),
        vec![PlanItem {
            id: 1,
            operation: Operation::SetStartupItemEnabled {
                item_id: item.id.clone(),
                enabled,
            },
        }],
    )
    .map_err(ServiceError::from)?;
    Ok(plan)
}

/// Aprova pela política e executa; o executor revalida o que for específico do sistema.
pub fn run_set_enabled(
    plan: Plan,
    policy: &Policy,
    execute: &dyn Fn(&str, bool) -> ItemStatus,
) -> Result<(ApprovedPlan, PlanResult), StartupError> {
    let approved = plan.approve(policy, &[]).map_err(ServiceError::from)?;
    let mut outcomes = Vec::new();
    for item in approved.plan().items() {
        let status = match &item.operation {
            Operation::SetStartupItemEnabled { item_id, enabled } => execute(item_id, *enabled),
            _ => ItemStatus::Failed {
                kind: klyn_core::plan::FailureKind::Other,
                detail: Some("operação inesperada".into()),
            },
        };
        outcomes.push(ItemOutcome {
            item_id: item.id,
            status,
        });
    }
    let result = PlanResult::new(&approved, outcomes).map_err(ServiceError::from)?;
    Ok((approved, result))
}

/// Executa um plano pelo auxiliar elevado (UAC): serviços e itens de todos os usuários. O plano é aprovado aqui
/// pela política (serviços protegidos barram tudo; desconhecidos exigem `strongly_confirmed`);
/// o auxiliar revalida tudo por conta própria.
pub fn run_elevated(
    plan: Plan,
    policy: &Policy,
    strongly_confirmed: &[u32],
    elevation: &dyn klyn_platform::Elevation,
) -> Result<(ApprovedPlan, PlanResult), StartupError> {
    let approved = plan
        .approve(policy, strongly_confirmed)
        .map_err(ServiceError::from)?;
    let result = elevation
        .execute(&approved, strongly_confirmed)
        .map_err(ServiceError::from)?;
    Ok((approved, result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::policy::PolicyContext;

    fn item(id: &str, source: StartupSource, enabled: bool) -> StartupItem {
        StartupItem {
            id: id.into(),
            name: id.into(),
            command: "x.exe".into(),
            source,
            enabled,
            publisher: None,
            signature: klyn_platform::model::SignatureStatus::Unknown,
        }
    }
    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "Ana".into(),
            own_pid: 1,
        })
    }

    #[test]
    fn plans_only_existing_user_items_that_change_state() {
        let ids = PlanIds::default();
        let list = vec![
            item("hkcu-run:A", StartupSource::RunKeyUser, true),
            item("hklm-run:B", StartupSource::RunKeyMachine, true),
            item("task:C", StartupSource::ScheduledTask, true),
        ];
        assert!(plan_set_enabled(&ids, &list, "hkcu-run:A", false).is_ok());
        assert!(matches!(
            plan_set_enabled(&ids, &list, "hkcu-run:A", true),
            Err(StartupError::AlreadyInState)
        ));
        assert!(plan_set_enabled(&ids, &list, "hklm-run:B", false).is_ok());
        assert!(needs_admin(StartupSource::RunKeyMachine));
        assert!(!needs_admin(StartupSource::RunKeyUser));
        assert!(plan_set_enabled(&ids, &list, "task:C", false).is_ok());
        assert!(matches!(
            plan_set_enabled(&ids, &list, "hkcu-run:Z", false),
            Err(StartupError::NotFound)
        ));
    }

    struct OkElevation;
    impl klyn_platform::Elevation for OkElevation {
        fn execute(&self, plan: &ApprovedPlan, _c: &[u32]) -> klyn_platform::Result<PlanResult> {
            let items = plan
                .plan()
                .items()
                .iter()
                .map(|i| ItemOutcome {
                    item_id: i.id,
                    status: ItemStatus::Succeeded,
                })
                .collect();
            Ok(PlanResult::new(plan, items).unwrap())
        }
    }

    fn service_plan(name: &str) -> Plan {
        Plan::new(
            PlanIds::default().next(),
            vec![PlanItem {
                id: 1,
                operation: Operation::SetServiceStartMode {
                    name: name.into(),
                    mode: klyn_core::plan::ServiceStartMode::Disabled,
                },
            }],
        )
        .unwrap()
    }

    #[test]
    fn service_changes_respect_the_policy_before_any_elevation() {
        // Protegido: barrado mesmo com confirmação.
        assert!(run_elevated(service_plan("RpcSs"), &policy(), &[1], &OkElevation).is_err());
        // Desconhecido: precisa da confirmação reforçada.
        assert!(run_elevated(
            service_plan("ServicoDeTerceiros"),
            &policy(),
            &[],
            &OkElevation
        )
        .is_err());
        assert!(run_elevated(
            service_plan("ServicoDeTerceiros"),
            &policy(),
            &[1],
            &OkElevation
        )
        .is_ok());
    }

    #[test]
    fn runs_the_executor_with_the_planned_values() {
        let ids = PlanIds::default();
        let list = vec![item("hkcu-run:A", StartupSource::RunKeyUser, true)];
        let plan = plan_set_enabled(&ids, &list, "hkcu-run:A", false).unwrap();
        let seen = std::sync::Mutex::new(Vec::new());
        let exec = |id: &str, en: bool| {
            seen.lock().unwrap().push((id.to_owned(), en));
            ItemStatus::Succeeded
        };
        let (_, result) = run_set_enabled(plan, &policy(), &exec).unwrap();
        assert_eq!(
            seen.lock().unwrap().as_slice(),
            [("hkcu-run:A".to_owned(), false)]
        );
        assert_eq!(result.items()[0].status, ItemStatus::Succeeded);
    }
}

//! Ponto de restauração antes de mudanças em serviços: monta o plano, aprova pela política e
//! entrega ao auxiliar elevado (UAC). Nunca é criado sem o usuário aceitar.

use crate::{PlanIds, ServiceError};
use klyn_core::plan::{ApprovedPlan, Operation, Plan, PlanItem, PlanResult};
use klyn_core::policy::Policy;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RestorePointError {
    #[error(transparent)]
    Service(#[from] ServiceError),
}

pub fn plan_create(ids: &PlanIds, description: &str) -> Result<Plan, RestorePointError> {
    let plan = Plan::new(
        ids.next(),
        vec![PlanItem {
            id: 1,
            operation: Operation::CreateRestorePoint {
                description: description.to_owned(),
            },
        }],
    )
    .map_err(ServiceError::from)?;
    Ok(plan)
}

/// Aprova pela política e executa pelo auxiliar elevado; ele revalida por conta própria.
pub fn run_elevated(
    plan: Plan,
    policy: &Policy,
    elevation: &dyn klyn_platform::Elevation,
) -> Result<(ApprovedPlan, PlanResult), RestorePointError> {
    let approved = plan.approve(policy, &[]).map_err(ServiceError::from)?;
    let result = elevation
        .execute(&approved, &[])
        .map_err(ServiceError::from)?;
    Ok((approved, result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::plan::ItemStatus;
    use klyn_core::policy::PolicyContext;
    use klyn_platform::PlatformError;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Fake(AtomicU32);
    impl klyn_platform::Elevation for Fake {
        fn execute(
            &self,
            plan: &ApprovedPlan,
            _confirmed: &[u32],
        ) -> Result<PlanResult, PlatformError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            let items = plan
                .plan()
                .items()
                .iter()
                .map(|i| klyn_core::plan::ItemOutcome {
                    item_id: i.id,
                    status: ItemStatus::Succeeded,
                })
                .collect();
            Ok(PlanResult::new(plan, items).unwrap())
        }
    }

    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "Ana".into(),
            own_pid: 1,
        })
    }

    #[test]
    fn valid_description_runs_once_through_elevation() {
        let ids = PlanIds::default();
        let plan = plan_create(&ids, "Klyn: antes de alterar serviço").unwrap();
        let fake = Fake(AtomicU32::new(0));
        let (_, result) = run_elevated(plan, &policy(), &fake).unwrap();
        assert_eq!(fake.0.load(Ordering::SeqCst), 1);
        assert_eq!(result.items()[0].status, ItemStatus::Succeeded);
    }

    #[test]
    fn invalid_description_never_reaches_elevation() {
        let ids = PlanIds::default();
        let plan = plan_create(&ids, "   ").unwrap();
        let fake = Fake(AtomicU32::new(0));
        assert!(run_elevated(plan, &policy(), &fake).is_err());
        assert_eq!(fake.0.load(Ordering::SeqCst), 0);
    }
}

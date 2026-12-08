//! Desinstalar aplicativos: o app precisa existir no inventário atual; a política sempre
//! exige confirmação reforçada (e recusa componentes protegidos). A remoção em si é feita
//! pelo desinstalador do programa ou pelo Windows (MSIX); o Klyn nunca apaga os arquivos.

use crate::{PlanIds, ServiceError};
use klyn_core::plan::{
    ApprovedPlan, FailureKind, ItemOutcome, ItemStatus, Operation, Plan, PlanItem, PlanResult,
};
use klyn_core::policy::{Policy, Verdict};
use klyn_platform::model::InstalledApp;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum UninstallError {
    #[error("aplicativo não encontrado")]
    NotFound,
    #[error(transparent)]
    Service(#[from] ServiceError),
}

fn find<'a>(apps: &'a [InstalledApp], app_id: &str) -> Result<&'a InstalledApp, UninstallError> {
    apps.iter()
        .find(|a| a.id == app_id)
        .ok_or(UninstallError::NotFound)
}

fn operation(app: &InstalledApp) -> Operation {
    Operation::UninstallApp {
        app_id: app.id.clone(),
        display_name: app.name.clone(),
    }
}

/// O que a política diz sobre desinstalar este app. Não altera nada.
pub fn review(
    apps: &[InstalledApp],
    app_id: &str,
    policy: &Policy,
) -> Result<(String, Verdict), UninstallError> {
    let app = find(apps, app_id)?;
    Ok((app.name.clone(), policy.check(&operation(app))))
}

pub fn plan_uninstall(
    ids: &PlanIds,
    apps: &[InstalledApp],
    app_id: &str,
) -> Result<Plan, UninstallError> {
    let app = find(apps, app_id)?;
    let plan = Plan::new(
        ids.next(),
        vec![PlanItem {
            id: 1,
            operation: operation(app),
        }],
    )
    .map_err(ServiceError::from)?;
    Ok(plan)
}

/// Aprova (a confirmação reforçada é obrigatória) e executa; o executor revalida.
pub fn run_uninstall(
    plan: Plan,
    policy: &Policy,
    strongly_confirmed: bool,
    execute: &dyn Fn(&str, &str) -> ItemStatus,
) -> Result<(ApprovedPlan, PlanResult), UninstallError> {
    let confirmed: &[u32] = if strongly_confirmed { &[1] } else { &[] };
    let approved = plan
        .approve(policy, confirmed)
        .map_err(ServiceError::from)?;
    let mut outcomes = Vec::new();
    for item in approved.plan().items() {
        let status = match &item.operation {
            Operation::UninstallApp {
                app_id,
                display_name,
            } => execute(app_id, display_name),
            _ => ItemStatus::Failed {
                kind: FailureKind::Other,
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

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::policy::{DenyReason, PolicyContext};
    use klyn_platform::model::AppKind;

    fn app(id: &str, name: &str) -> InstalledApp {
        InstalledApp {
            id: id.into(),
            kind: AppKind::Win32,
            name: name.into(),
            version: None,
            publisher: None,
            install_location: None,
            size_bytes: None,
            installed_ms: None,
        }
    }
    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "Ana".into(),
            own_pid: 1,
        })
    }

    #[test]
    fn unknown_app_is_not_found() {
        let ids = PlanIds::default();
        assert!(matches!(
            plan_uninstall(&ids, &[], "win32:cu|x"),
            Err(UninstallError::NotFound)
        ));
    }

    #[test]
    fn review_reports_strong_confirmation_or_deny() {
        let apps = [app("win32:cu|a", "Foo"), app("win32:cu|k", "Klyn")];
        let (_, v) = review(&apps, "win32:cu|a", &policy()).unwrap();
        assert!(matches!(v, Verdict::RequireStrongConfirmation(_)));
        let (_, v) = review(&apps, "win32:cu|k", &policy()).unwrap();
        assert_eq!(v, Verdict::Deny(DenyReason::ProtectedApp));
    }

    #[test]
    fn run_requires_strong_confirmation_and_never_executes_without_it() {
        let ids = PlanIds::default();
        let apps = [app("win32:cu|a", "Foo")];
        let plan = plan_uninstall(&ids, &apps, "win32:cu|a").unwrap();
        let called = std::cell::Cell::new(false);
        let r = run_uninstall(plan, &policy(), false, &|_, _| {
            called.set(true);
            ItemStatus::Succeeded
        });
        assert!(r.is_err());
        assert!(!called.get());
    }

    #[test]
    fn run_executes_once_when_confirmed() {
        let ids = PlanIds::default();
        let apps = [app("win32:cu|a", "Foo")];
        let plan = plan_uninstall(&ids, &apps, "win32:cu|a").unwrap();
        let (_, result) = run_uninstall(plan, &policy(), true, &|id, name| {
            assert_eq!((id, name), ("win32:cu|a", "Foo"));
            ItemStatus::Succeeded
        })
        .unwrap();
        assert_eq!(result.items().len(), 1);
        assert_eq!(result.items()[0].status, ItemStatus::Succeeded);
    }

    #[test]
    fn protected_app_is_refused_even_if_confirmed() {
        let ids = PlanIds::default();
        let apps = [app("win32:cu|k", "Klyn")];
        let plan = plan_uninstall(&ids, &apps, "win32:cu|k").unwrap();
        assert!(run_uninstall(plan, &policy(), true, &|_, _| ItemStatus::Succeeded).is_err());
    }
}

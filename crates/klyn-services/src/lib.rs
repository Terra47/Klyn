//! Serviços (casos de uso): montam planos a partir das portas e das políticas do núcleo.
//! Não conhecem SO; só falam com `klyn-core` e as portas de `klyn-platform`.

use klyn_core::plan::{Operation, Plan, PlanError, PlanId, PlanItem, ServiceStartMode};
use klyn_platform::model::{ProcessInfo, ServiceInfo};
use klyn_platform::{PlatformError, ProcessSource, ServiceControl};
use std::sync::atomic::{AtomicU64, Ordering};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error("plano inválido: {0}")]
    Plan(#[from] PlanError),
    #[error("alvo não encontrado")]
    NotFound,
}

/// Gera `PlanId`s únicos dentro do processo.
#[derive(Debug, Default)]
pub struct PlanIds(AtomicU64);

impl PlanIds {
    pub fn next(&self) -> PlanId {
        PlanId(self.0.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

/// Casos de uso sobre processos.
pub struct ProcessService<'a> {
    source: &'a dyn ProcessSource,
    ids: &'a PlanIds,
}

impl<'a> ProcessService<'a> {
    pub fn new(source: &'a dyn ProcessSource, ids: &'a PlanIds) -> Self {
        Self { source, ids }
    }

    pub fn list(&self) -> Result<Vec<ProcessInfo>, ServiceError> {
        Ok(self.source.processes()?)
    }

    /// Monta (sem executar) um plano para encerrar um processo. A política decide depois,
    /// na revisão, se o plano é permitido.
    pub fn plan_end_process(&self, pid: u32) -> Result<Plan, ServiceError> {
        let proc = self
            .source
            .processes()?
            .into_iter()
            .find(|p| p.pid == pid)
            .ok_or(ServiceError::NotFound)?;
        let item = PlanItem {
            id: 1,
            operation: Operation::EndProcess {
                pid,
                image_name: proc.image_name,
            },
        };
        Ok(Plan::new(self.ids.next(), vec![item])?)
    }
}

/// Casos de uso sobre serviços do sistema.
pub struct ServiceService<'a> {
    control: &'a dyn ServiceControl,
    ids: &'a PlanIds,
}

impl<'a> ServiceService<'a> {
    pub fn new(control: &'a dyn ServiceControl, ids: &'a PlanIds) -> Self {
        Self { control, ids }
    }

    pub fn list(&self) -> Result<Vec<ServiceInfo>, ServiceError> {
        Ok(self.control.services()?)
    }

    pub fn plan_set_start_mode(
        &self,
        name: &str,
        mode: ServiceStartMode,
    ) -> Result<Plan, ServiceError> {
        let exists = self
            .control
            .services()?
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(name));
        if !exists {
            return Err(ServiceError::NotFound);
        }
        let item = PlanItem {
            id: 1,
            operation: Operation::SetServiceStartMode {
                name: name.to_owned(),
                mode,
            },
        };
        Ok(Plan::new(self.ids.next(), vec![item])?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::policy::{Policy, PolicyContext};
    use klyn_platform::model::{Access, ServiceState};

    struct FakeProcs;
    impl ProcessSource for FakeProcs {
        fn processes(&self) -> klyn_platform::Result<Vec<ProcessInfo>> {
            let mk = |pid, name: &str| ProcessInfo {
                pid,
                parent_pid: Access::Denied,
                image_name: name.into(),
                path: Access::Denied,
                working_set_bytes: Access::Denied,
                threads: Access::Denied,
            };
            Ok(vec![
                mk(4, "System"),
                mk(200, "csrss.exe"),
                mk(900, "notepad.exe"),
            ])
        }
    }

    struct FakeServices;
    impl ServiceControl for FakeServices {
        fn services(&self) -> klyn_platform::Result<Vec<ServiceInfo>> {
            Ok(vec![
                ServiceInfo {
                    name: "WinDefend".into(),
                    display_name: "Microsoft Defender".into(),
                    state: ServiceState::Running,
                    start_mode: Access::Available(ServiceStartMode::Automatic),
                },
                ServiceInfo {
                    name: "Spooler".into(),
                    display_name: "Spooler".into(),
                    state: ServiceState::Running,
                    start_mode: Access::Available(ServiceStartMode::Automatic),
                },
            ])
        }
    }

    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "terra".into(),
            own_pid: 1234,
        })
    }

    #[test]
    fn end_process_plan_for_critical_process_is_denied_by_review() {
        let ids = PlanIds::default();
        let svc = ProcessService::new(&FakeProcs, &ids);
        let plan = svc.plan_end_process(200).unwrap_or_else(|_| unreachable!());
        assert_eq!(plan.review(&policy()).denied(), vec![1]);
        assert!(plan.approve(&policy(), &[]).is_err());
    }

    #[test]
    fn end_process_plan_for_ordinary_process_is_allowed() {
        let ids = PlanIds::default();
        let svc = ProcessService::new(&FakeProcs, &ids);
        let plan = svc.plan_end_process(900).unwrap_or_else(|_| unreachable!());
        assert!(plan.review(&policy()).denied().is_empty());
        assert!(plan.approve(&policy(), &[]).is_ok());
    }

    #[test]
    fn unknown_pid_is_not_found() {
        let ids = PlanIds::default();
        let svc = ProcessService::new(&FakeProcs, &ids);
        assert!(matches!(
            svc.plan_end_process(7),
            Err(ServiceError::NotFound)
        ));
    }

    #[test]
    fn protected_service_plan_is_denied() {
        let ids = PlanIds::default();
        let svc = ServiceService::new(&FakeServices, &ids);
        let plan = svc
            .plan_set_start_mode("WinDefend", ServiceStartMode::Disabled)
            .unwrap_or_else(|_| unreachable!());
        assert_eq!(plan.review(&policy()).denied(), vec![1]);
    }

    #[test]
    fn plan_ids_are_unique() {
        let ids = PlanIds::default();
        assert_ne!(ids.next(), ids.next());
    }
}

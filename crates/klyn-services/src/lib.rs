//! Serviços (casos de uso): montam planos a partir das portas e das políticas do núcleo.
//! Não conhecem SO; só falam com `klyn-core` e as portas de `klyn-platform`.

pub mod autoclean;
pub mod cleanup;
pub mod cleanup_scan;
pub mod relocate;
pub mod residue_scan;
pub mod restore_point;
pub mod scan;
pub mod search;
pub mod startup;
pub mod startup_impact;
pub mod storage;
pub mod uninstall;
pub mod walk;
use klyn_core::plan::{
    ApprovalError, ApprovedPlan, ItemOutcome, ItemStatus, Operation, Plan, PlanError, PlanId,
    PlanItem, PlanResult, ResultError, ServiceStartMode,
};
use klyn_core::policy::{DenyReason, Policy, Verdict};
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
    #[error("processo protegido do sistema: o Klyn não o encerra")]
    Protected,
    #[error("plano não aprovado: {0}")]
    NotApproved(#[from] ApprovalError),
    #[error("resultado inválido: {0}")]
    BadResult(#[from] ResultError),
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

    /// O processo é protegido (nome, caminho do Windows/Defender, ou caminho desconhecido)?
    fn is_protected(&self, pid: u32, policy: &Policy) -> Result<bool, ServiceError> {
        let proc = self
            .source
            .processes()?
            .into_iter()
            .find(|p| p.pid == pid)
            .ok_or(ServiceError::NotFound)?;
        let path = match &proc.path {
            klyn_platform::model::Access::Available(p) => Some(p.as_str()),
            _ => None,
        };
        Ok(policy.is_protected_process(pid, &proc.image_name, path))
    }

    /// Pré-visualização do encerramento: o que a política diz sobre este processo, agora.
    pub fn review_end_process(
        &self,
        pid: u32,
        policy: &Policy,
    ) -> Result<(String, Verdict), ServiceError> {
        let plan = self.plan_end_process(pid)?;
        if self.is_protected(pid, policy)? {
            let name = match &plan.items()[0].operation {
                Operation::EndProcess { image_name, .. } => image_name.clone(),
                _ => String::new(),
            };
            return Ok((name, Verdict::Deny(DenyReason::CriticalProcess)));
        }
        let verdict = plan
            .review(policy)
            .items
            .first()
            .map(|i| i.verdict)
            .ok_or(ServiceError::NotFound)?;
        let name = match &plan.items()[0].operation {
            Operation::EndProcess { image_name, .. } => image_name.clone(),
            _ => String::new(),
        };
        Ok((name, verdict))
    }

    /// Planeja, aprova pela política (com a confirmação reforçada, se o usuário deu) e executa
    /// com `execute`, que deve revalidar por conta própria. Devolve o plano aprovado e o
    /// resultado para o chamador gravar no diário. Plano recusado nunca chega a executar.
    pub fn end_process(
        &self,
        pid: u32,
        policy: &Policy,
        strongly_confirmed: bool,
        execute: &dyn Fn(&PlanItem) -> ItemStatus,
    ) -> Result<(ApprovedPlan, PlanResult), ServiceError> {
        let plan = self.plan_end_process(pid)?;
        if self.is_protected(pid, policy)? {
            return Err(ServiceError::Protected);
        }
        let confirmed: Vec<u32> = if strongly_confirmed {
            plan.items().iter().map(|i| i.id).collect()
        } else {
            Vec::new()
        };
        let approved = plan.approve(policy, &confirmed)?;
        let outcomes = approved
            .plan()
            .items()
            .iter()
            .map(|item| ItemOutcome {
                item_id: item.id,
                status: execute(item),
            })
            .collect();
        let result = PlanResult::new(&approved, outcomes)?;
        Ok((approved, result))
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
            let mk = |pid, name: &str, path: Access<String>| ProcessInfo {
                pid,
                parent_pid: Access::Denied,
                image_name: name.into(),
                path,
                working_set_bytes: Access::Denied,
                private_bytes: Access::Denied,
                threads: Access::Denied,
                cpu_time_100ns: Access::Denied,
            };
            Ok(vec![
                mk(4, "System", Access::Denied),
                mk(200, "csrss.exe", Access::Denied),
                mk(
                    900,
                    "notepad.exe",
                    Access::Available(r"C:\Apps\notepad.exe".into()),
                ),
                // Caminho que o sistema não revela: protegido por precaução.
                mk(901, "misterio.exe", Access::Denied),
                // Fora da lista de nomes, mas dentro da pasta do Windows: protegido pelo caminho.
                mk(
                    902,
                    "RuntimeBroker.exe",
                    Access::Available(r"C:\Windows\System32\RuntimeBroker.exe".into()),
                ),
            ])
        }
    }

    #[test]
    fn ending_a_normal_process_executes_and_returns_a_result() {
        let ids = PlanIds::default();
        let svc = ProcessService::new(&FakeProcs, &ids);
        let ran = std::cell::Cell::new(0);
        let (approved, result) = svc
            .end_process(900, &policy(), false, &|_| {
                ran.set(ran.get() + 1);
                ItemStatus::Succeeded
            })
            .unwrap();
        assert_eq!(ran.get(), 1);
        assert_eq!(approved.plan().items().len(), 1);
        assert_eq!(result.items()[0].status, ItemStatus::Succeeded);
    }

    #[test]
    fn critical_process_is_refused_and_never_executed() {
        let ids = PlanIds::default();
        let svc = ProcessService::new(&FakeProcs, &ids);
        let ran = std::cell::Cell::new(false);
        let err = svc
            .end_process(200, &policy(), true, &|_| {
                ran.set(true);
                ItemStatus::Succeeded
            })
            .unwrap_err();
        assert!(matches!(err, ServiceError::Protected), "{err:?}");
        assert!(!ran.get(), "executor não pode rodar para plano recusado");
    }

    #[test]
    fn review_reports_verdict_and_name() {
        let ids = PlanIds::default();
        let svc = ProcessService::new(&FakeProcs, &ids);
        let (name, verdict) = svc.review_end_process(900, &policy()).unwrap();
        assert_eq!(name, "notepad.exe");
        assert_eq!(verdict, Verdict::Allow);
        let (_, verdict) = svc.review_end_process(200, &policy()).unwrap();
        assert!(matches!(verdict, Verdict::Deny(_)));
        assert!(matches!(
            svc.review_end_process(31337, &policy()),
            Err(ServiceError::NotFound)
        ));
    }

    #[test]
    fn protected_by_path_or_unknown_path_never_executes() {
        let ids = PlanIds::default();
        let svc = ProcessService::new(&FakeProcs, &ids);
        for pid in [901, 902] {
            let ran = std::cell::Cell::new(false);
            let err = svc
                .end_process(pid, &policy(), true, &|_| {
                    ran.set(true);
                    ItemStatus::Succeeded
                })
                .unwrap_err();
            assert!(matches!(err, ServiceError::Protected), "{pid}: {err:?}");
            assert!(!ran.get());
            let (_, verdict) = svc.review_end_process(pid, &policy()).unwrap();
            assert!(matches!(verdict, Verdict::Deny(_)), "{pid}");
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

//! Revalidação e execução. A parte específica do SO fica atrás de `ItemExecutor`.

use crate::protocol::{RejectReason, Request, Response, PROTOCOL_VERSION};
use klyn_core::plan::{ApprovalError, FailureKind, ItemOutcome, ItemStatus, PlanItem, PlanResult};
use klyn_core::policy::{Policy, PolicyContext, Verdict};

/// Executa UM item já revalidado. Implementações reais (Windows) abrem sem seguir pontos de
/// reanálise, confirmam o alvo pelo handle e agem pelo handle.
pub trait ItemExecutor {
    fn execute(&self, item: &PlanItem) -> ItemStatus;
}

/// Trata um pedido: confere versão, REVALIDA o plano inteiro com as políticas (nunca confia na
/// aprovação do cliente) e executa item a item, revalidando cada item de novo imediatamente antes.
pub fn run_request(request: Request, executor: &dyn ItemExecutor) -> Response {
    if request.version != PROTOCOL_VERSION {
        return Response::Rejected {
            plan_id: Some(request.plan.id()),
            reason: RejectReason::UnsupportedVersion {
                got: request.version,
                expected: PROTOCOL_VERSION,
            },
        };
    }

    let policy = Policy::new(PolicyContext {
        current_user: request.requesting_user.clone(),
        own_pid: request.client_pid,
    });
    let plan_id = request.plan.id();

    let approved = match request.plan.approve(&policy, &request.strongly_confirmed) {
        Ok(a) => a,
        Err(ApprovalError::Denied(item_ids)) => {
            return Response::Rejected {
                plan_id: Some(plan_id),
                reason: RejectReason::PolicyDenied { item_ids },
            }
        }
        Err(ApprovalError::NeedsStrongConfirmation(item_ids)) => {
            return Response::Rejected {
                plan_id: Some(plan_id),
                reason: RejectReason::NeedsStrongConfirmation { item_ids },
            }
        }
    };

    let mut outcomes = Vec::with_capacity(approved.plan().items().len());
    for item in approved.plan().items() {
        // Revalidação por item, logo antes de agir.
        let status = if matches!(policy.check(&item.operation), Verdict::Deny(_)) {
            ItemStatus::Failed {
                kind: FailureKind::PolicyDenied,
                detail: None,
            }
        } else {
            executor.execute(item)
        };
        outcomes.push(ItemOutcome {
            item_id: item.id,
            status,
        });
    }

    match PlanResult::new(&approved, outcomes) {
        Ok(result) => Response::Completed {
            plan_id: result.plan_id(),
            items: result.items().to_vec(),
        },
        // Não deve ocorrer: cobrimos cada item exatamente uma vez.
        Err(_) => Response::Rejected {
            plan_id: Some(plan_id),
            reason: RejectReason::Malformed,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::plan::{Operation, Plan, PlanId};
    use std::cell::RefCell;

    struct Recorder(RefCell<Vec<u32>>);
    impl ItemExecutor for Recorder {
        fn execute(&self, item: &PlanItem) -> ItemStatus {
            self.0.borrow_mut().push(item.id);
            ItemStatus::Succeeded
        }
    }

    fn request(items: Vec<PlanItem>, strong: Vec<u32>) -> Request {
        Request {
            version: PROTOCOL_VERSION,
            requesting_user: "terra".into(),
            client_pid: 4242,
            plan: Plan::new(PlanId(1), items).unwrap_or_else(|_| unreachable!()),
            strongly_confirmed: strong,
        }
    }

    fn delete(id: u32, path: &str) -> PlanItem {
        PlanItem {
            id,
            operation: Operation::DeletePath { path: path.into() },
        }
    }

    #[test]
    fn allowed_plan_runs_every_item() {
        let rec = Recorder(RefCell::new(vec![]));
        let req = request(
            vec![
                delete(1, r"C:\Users\terra\AppData\Local\Temp\a.tmp"),
                delete(2, r"C:\Users\terra\AppData\Local\Temp\b.tmp"),
            ],
            vec![],
        );
        match run_request(req, &rec) {
            Response::Completed { items, .. } => assert_eq!(items.len(), 2),
            other => panic!("esperava Completed, veio {other:?}"),
        }
        assert_eq!(*rec.0.borrow(), vec![1, 2]);
    }

    #[test]
    fn one_denied_item_blocks_everything_and_nothing_runs() {
        let rec = Recorder(RefCell::new(vec![]));
        let req = request(
            vec![
                delete(1, r"C:\Users\terra\AppData\Local\Temp\a.tmp"),
                delete(2, r"C:\Windows\System32\drivers\etc\hosts"),
            ],
            vec![],
        );
        match run_request(req, &rec) {
            Response::Rejected {
                reason: RejectReason::PolicyDenied { item_ids },
                ..
            } => assert_eq!(item_ids, vec![2]),
            other => panic!("esperava PolicyDenied, veio {other:?}"),
        }
        assert!(rec.0.borrow().is_empty(), "nada pode executar");
    }

    #[test]
    fn disguised_system_path_is_denied() {
        let rec = Recorder(RefCell::new(vec![]));
        let req = request(
            vec![delete(
                1,
                r"C:\Users\terra\..\..\Windows\System32\config\SAM",
            )],
            vec![],
        );
        assert!(matches!(
            run_request(req, &rec),
            Response::Rejected {
                reason: RejectReason::PolicyDenied { .. },
                ..
            }
        ));
        assert!(rec.0.borrow().is_empty());
    }

    #[test]
    fn wrong_version_is_rejected() {
        let rec = Recorder(RefCell::new(vec![]));
        let mut req = request(
            vec![delete(1, r"C:\Users\terra\AppData\Local\Temp\a.tmp")],
            vec![],
        );
        req.version = PROTOCOL_VERSION + 1;
        assert!(matches!(
            run_request(req, &rec),
            Response::Rejected {
                reason: RejectReason::UnsupportedVersion { .. },
                ..
            }
        ));
        assert!(rec.0.borrow().is_empty());
    }

    #[test]
    fn client_cannot_claim_strong_confirmation_for_denied_item() {
        let rec = Recorder(RefCell::new(vec![]));
        let req = request(vec![delete(1, r"C:\Windows\notepad.exe")], vec![1]);
        assert!(matches!(
            run_request(req, &rec),
            Response::Rejected {
                reason: RejectReason::PolicyDenied { .. },
                ..
            }
        ));
    }

    #[test]
    fn plan_with_duplicate_ids_cannot_even_be_deserialized() {
        let json = r#"{"version":1,"requesting_user":"terra","client_pid":1,
            "plan":{"id":1,"items":[
              {"id":1,"operation":{"DeletePath":{"path":"C:\\Users\\terra\\AppData\\Local\\Temp\\a"}}},
              {"id":1,"operation":{"DeletePath":{"path":"C:\\Users\\terra\\AppData\\Local\\Temp\\b"}}}]},
            "strongly_confirmed":[]}"#;
        assert!(serde_json::from_str::<Request>(json).is_err());
    }

    #[test]
    fn unknown_fields_and_unknown_operations_are_refused() {
        let extra = r#"{"version":1,"requesting_user":"terra","client_pid":1,"comando":"cmd /c calc",
            "plan":{"id":1,"items":[{"id":1,"operation":{"EndProcess":{"pid":9,"image_name":"x.exe"}}}]},
            "strongly_confirmed":[]}"#;
        assert!(serde_json::from_str::<Request>(extra).is_err());
        let unknown_op = r#"{"version":1,"requesting_user":"terra","client_pid":1,
            "plan":{"id":1,"items":[{"id":1,"operation":{"RunCommand":{"line":"calc"}}}]},
            "strongly_confirmed":[]}"#;
        assert!(serde_json::from_str::<Request>(unknown_op).is_err());
    }

    #[test]
    fn executor_failure_is_reported_item_by_item() {
        struct Failing;
        impl ItemExecutor for Failing {
            fn execute(&self, item: &PlanItem) -> ItemStatus {
                if item.id == 2 {
                    ItemStatus::Failed {
                        kind: FailureKind::InUse,
                        detail: None,
                    }
                } else {
                    ItemStatus::Succeeded
                }
            }
        }
        let req = request(
            vec![
                delete(1, r"C:\Users\terra\AppData\Local\Temp\a.tmp"),
                delete(2, r"C:\Users\terra\AppData\Local\Temp\b.tmp"),
            ],
            vec![],
        );
        match run_request(req, &Failing) {
            Response::Completed { items, .. } => {
                assert_eq!(items[0].status, ItemStatus::Succeeded);
                assert!(matches!(items[1].status, ItemStatus::Failed { .. }));
            }
            other => panic!("veio {other:?}"),
        }
    }
}

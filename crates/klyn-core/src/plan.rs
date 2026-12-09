//! Modelo Plan/Apply (KLYN_GUIDE.md, seção 10.3): plano → pré-visualização → confirmação → aplicação.
//!
//! Só existe um caminho para executar algo que altera o sistema: obter um [`ApprovedPlan`], que
//! o próprio núcleo cria após revisar todos os itens contra as políticas. O resultado de um plano
//! é sempre item por item; "parcial" é parcial e nunca vira sucesso.

use crate::policy::{Policy, Verdict};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PlanId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceStartMode {
    Automatic,
    Manual,
    Disabled,
}

/// Operações conhecidas. Nunca comandos nem caminhos arbitrários para executar (regra 1, 10.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operation {
    /// Apaga um arquivo ou pasta (para a Lixeira/quarentena, conforme o executor).
    DeletePath {
        path: String,
    },
    SetServiceStartMode {
        name: String,
        mode: ServiceStartMode,
    },
    EndProcess {
        pid: u32,
        image_name: String,
    },
    SetStartupItemEnabled {
        item_id: String,
        enabled: bool,
    },
    /// Desinstala um aplicativo pelo desinstalador do próprio programa (Win32) ou pela
    /// remoção de pacote do Windows (MSIX). `app_id` identifica o app no inventário;
    /// `display_name` é o nome mostrado ao usuário e avaliado pela política.
    UninstallApp {
        app_id: String,
        display_name: String,
    },
    /// Pede ao Windows um ponto de restauração do sistema (precisa de administrador).
    CreateRestorePoint {
        description: String,
    },
}

impl Operation {
    /// Nome estável do tipo de operação (usado no diário).
    pub fn kind(&self) -> &'static str {
        match self {
            Operation::DeletePath { .. } => "delete_path",
            Operation::SetServiceStartMode { .. } => "set_service_start_mode",
            Operation::EndProcess { .. } => "end_process",
            Operation::SetStartupItemEnabled { .. } => "set_startup_item_enabled",
            Operation::UninstallApp { .. } => "uninstall_app",
            Operation::CreateRestorePoint { .. } => "create_restore_point",
        }
    }

    /// Alvo legível da operação (caminho, serviço, processo ou item).
    pub fn target(&self) -> String {
        match self {
            Operation::DeletePath { path } => path.clone(),
            Operation::UninstallApp { display_name, .. } => display_name.clone(),
            Operation::CreateRestorePoint { description } => description.clone(),
            Operation::SetServiceStartMode { name, mode } => format!("{name} -> {mode:?}"),
            Operation::EndProcess { pid, image_name } => format!("{image_name} (pid {pid})"),
            Operation::SetStartupItemEnabled { item_id, enabled } => {
                format!(
                    "{item_id} -> {}",
                    if *enabled { "ativado" } else { "desativado" }
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanItem {
    pub id: u32,
    pub operation: Operation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PlanError {
    #[error("um plano precisa de pelo menos um item")]
    Empty,
    #[error("identificadores de item repetidos")]
    DuplicateItemId,
}

/// Desserializar passa por `Plan::new`: um plano recebido por um canal (IPC) nunca escapa das
/// invariantes (não vazio, ids de item únicos).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawPlan")]
pub struct Plan {
    id: PlanId,
    items: Vec<PlanItem>,
}

#[derive(Deserialize)]
struct RawPlan {
    id: PlanId,
    items: Vec<PlanItem>,
}

impl TryFrom<RawPlan> for Plan {
    type Error = PlanError;

    fn try_from(raw: RawPlan) -> Result<Self, PlanError> {
        Plan::new(raw.id, raw.items)
    }
}

/// Veredito de um item na pré-visualização.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemReview {
    pub item_id: u32,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanReview {
    pub plan_id: PlanId,
    pub items: Vec<ItemReview>,
}

impl PlanReview {
    pub fn denied(&self) -> Vec<u32> {
        self.items
            .iter()
            .filter(|i| matches!(i.verdict, Verdict::Deny(_)))
            .map(|i| i.item_id)
            .collect()
    }

    pub fn needing_strong_confirmation(&self) -> Vec<u32> {
        self.items
            .iter()
            .filter(|i| matches!(i.verdict, Verdict::RequireStrongConfirmation(_)))
            .map(|i| i.item_id)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ApprovalError {
    #[error("itens recusados pelas políticas: {0:?}")]
    Denied(Vec<u32>),
    #[error("itens exigem confirmação reforçada: {0:?}")]
    NeedsStrongConfirmation(Vec<u32>),
}

impl Plan {
    pub fn new(id: PlanId, items: Vec<PlanItem>) -> Result<Self, PlanError> {
        if items.is_empty() {
            return Err(PlanError::Empty);
        }
        let unique: BTreeSet<u32> = items.iter().map(|i| i.id).collect();
        if unique.len() != items.len() {
            return Err(PlanError::DuplicateItemId);
        }
        Ok(Self { id, items })
    }

    pub fn id(&self) -> PlanId {
        self.id
    }

    pub fn items(&self) -> &[PlanItem] {
        &self.items
    }

    /// Pré-visualização: o que cada item recebe das políticas. Não altera nada.
    pub fn review(&self, policy: &Policy) -> PlanReview {
        PlanReview {
            plan_id: self.id,
            items: self
                .items
                .iter()
                .map(|i| ItemReview {
                    item_id: i.id,
                    verdict: policy.check(&i.operation),
                })
                .collect(),
        }
    }

    /// Aprova o plano. Revisa de novo (nunca confia em revisão anterior). Itens recusados
    /// bloqueiam o plano inteiro; itens que pedem confirmação reforçada precisam estar em
    /// `strongly_confirmed`.
    pub fn approve(
        self,
        policy: &Policy,
        strongly_confirmed: &[u32],
    ) -> Result<ApprovedPlan, ApprovalError> {
        let review = self.review(policy);
        let denied = review.denied();
        if !denied.is_empty() {
            return Err(ApprovalError::Denied(denied));
        }
        let missing: Vec<u32> = review
            .needing_strong_confirmation()
            .into_iter()
            .filter(|id| !strongly_confirmed.contains(id))
            .collect();
        if !missing.is_empty() {
            return Err(ApprovalError::NeedsStrongConfirmation(missing));
        }
        Ok(ApprovedPlan { plan: self })
    }
}

/// Plano que passou pelas políticas e pela confirmação do usuário. Só o núcleo cria este tipo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApprovedPlan {
    plan: Plan,
}

impl ApprovedPlan {
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Revalidação para o auxiliar elevado: o plano chega por um canal, então não é confiável por
    /// si só. Devolve o primeiro item que as políticas agora recusam, se houver.
    pub fn first_denied(&self, policy: &Policy) -> Option<u32> {
        self.plan.review(policy).denied().first().copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FailureKind {
    AccessDenied,
    NotFound,
    InUse,
    /// Recusado pelas políticas durante a execução (revalidação).
    PolicyDenied,
    /// O alvo mudou entre o plano e a execução (ex.: junção trocada). Nada foi alterado.
    TargetChanged,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemStatus {
    Succeeded,
    /// Não executado de propósito (ex.: já não existe). Não conta como sucesso.
    Skipped,
    Failed {
        kind: FailureKind,
        detail: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemOutcome {
    pub item_id: u32,
    pub status: ItemStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanStatus {
    Success,
    Partial,
    Failure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ResultError {
    #[error("o resultado precisa ter exatamente um item para cada item do plano")]
    ItemMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanResult {
    plan_id: PlanId,
    items: Vec<ItemOutcome>,
}

impl PlanResult {
    pub fn new(plan: &ApprovedPlan, items: Vec<ItemOutcome>) -> Result<Self, ResultError> {
        let expected: BTreeSet<u32> = plan.plan().items().iter().map(|i| i.id).collect();
        let got: BTreeSet<u32> = items.iter().map(|i| i.item_id).collect();
        if expected != got || items.len() != expected.len() {
            return Err(ResultError::ItemMismatch);
        }
        Ok(Self {
            plan_id: plan.plan().id(),
            items,
        })
    }

    pub fn plan_id(&self) -> PlanId {
        self.plan_id
    }

    pub fn items(&self) -> &[ItemOutcome] {
        &self.items
    }

    /// `Success` só se **todos** os itens tiveram sucesso; `Failure` se nenhum teve.
    pub fn status(&self) -> PlanStatus {
        let ok = self
            .items
            .iter()
            .filter(|i| i.status == ItemStatus::Succeeded)
            .count();
        if ok == self.items.len() {
            PlanStatus::Success
        } else if ok == 0 {
            PlanStatus::Failure
        } else {
            PlanStatus::Partial
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::{ConfirmReason, DenyReason, PolicyContext};

    fn policy() -> Policy {
        Policy::new(PolicyContext {
            current_user: "Ana".into(),
            own_pid: 1,
        })
    }

    fn del(id: u32, path: &str) -> PlanItem {
        PlanItem {
            id,
            operation: Operation::DeletePath { path: path.into() },
        }
    }

    #[test]
    fn plan_needs_items_with_unique_ids() {
        assert_eq!(Plan::new(PlanId(1), vec![]), Err(PlanError::Empty));
        assert_eq!(
            Plan::new(PlanId(1), vec![del(1, r"C:\Temp\a"), del(1, r"C:\Temp\b")]),
            Err(PlanError::DuplicateItemId)
        );
    }

    #[test]
    fn review_reports_each_item() {
        let plan = Plan::new(
            PlanId(7),
            vec![
                del(1, r"C:\Temp\a"),
                del(2, r"C:\Windows\System32"),
                del(3, r"C:\Users\Ana\Desktop\x"),
            ],
        )
        .unwrap();
        let review = plan.review(&policy());
        assert_eq!(review.items[0].verdict, Verdict::Allow);
        assert_eq!(
            review.items[1].verdict,
            Verdict::Deny(DenyReason::WindowsDirectory)
        );
        assert_eq!(
            review.items[2].verdict,
            Verdict::RequireStrongConfirmation(ConfirmReason::UserDataFolder)
        );
        assert_eq!(review.denied(), vec![2]);
        assert_eq!(review.needing_strong_confirmation(), vec![3]);
    }

    #[test]
    fn one_denied_item_blocks_the_whole_plan() {
        let plan = Plan::new(
            PlanId(1),
            vec![del(1, r"C:\Temp\a"), del(2, r"C:\Windows\notepad.exe")],
        )
        .unwrap();
        // Confirmar tudo não ajuda: recusa é recusa.
        assert_eq!(
            plan.approve(&policy(), &[1, 2]),
            Err(ApprovalError::Denied(vec![2]))
        );
    }

    #[test]
    fn strong_confirmation_must_name_the_item() {
        let make = || Plan::new(PlanId(1), vec![del(1, r"C:\Users\Ana\Documents\a.docx")]).unwrap();
        assert_eq!(
            make().approve(&policy(), &[]),
            Err(ApprovalError::NeedsStrongConfirmation(vec![1]))
        );
        assert_eq!(
            make().approve(&policy(), &[2]),
            Err(ApprovalError::NeedsStrongConfirmation(vec![1]))
        );
        assert!(make().approve(&policy(), &[1]).is_ok());
    }

    #[test]
    fn helper_revalidation_catches_a_plan_that_no_longer_passes() {
        let plan = Plan::new(PlanId(1), vec![del(1, r"C:\Temp\a")]).unwrap();
        let approved = plan.approve(&policy(), &[]).unwrap();
        assert_eq!(approved.first_denied(&policy()), None);
        // Mesmo plano visto por outro usuário atual: o perfil muda de dono, mas Temp segue livre.
        // Já um plano forjado que chegue ao auxiliar com caminho protegido é barrado:
        let forged = ApprovedPlan {
            plan: Plan::new(PlanId(2), vec![del(9, r"C:\Windows\System32\x.dll")]).unwrap(),
        };
        assert_eq!(forged.first_denied(&policy()), Some(9));
    }

    fn outcome(id: u32, status: ItemStatus) -> ItemOutcome {
        ItemOutcome {
            item_id: id,
            status,
        }
    }

    fn approved_two() -> ApprovedPlan {
        Plan::new(PlanId(1), vec![del(1, r"C:\Temp\a"), del(2, r"C:\Temp\b")])
            .unwrap()
            .approve(&policy(), &[])
            .unwrap()
    }

    #[test]
    fn result_status_never_reports_success_for_partial_work() {
        let plan = approved_two();
        let fail = ItemStatus::Failed {
            kind: FailureKind::InUse,
            detail: None,
        };
        let ok = |a, b| {
            PlanResult::new(&plan, vec![outcome(1, a), outcome(2, b)])
                .unwrap()
                .status()
        };
        assert_eq!(
            ok(ItemStatus::Succeeded, ItemStatus::Succeeded),
            PlanStatus::Success
        );
        assert_eq!(ok(ItemStatus::Succeeded, fail.clone()), PlanStatus::Partial);
        assert_eq!(
            ok(ItemStatus::Succeeded, ItemStatus::Skipped),
            PlanStatus::Partial
        );
        assert_eq!(ok(fail.clone(), fail), PlanStatus::Failure);
        assert_eq!(
            ok(ItemStatus::Skipped, ItemStatus::Skipped),
            PlanStatus::Failure
        );
    }

    #[test]
    fn result_must_cover_every_item_exactly_once() {
        let plan = approved_two();
        let s = || ItemStatus::Succeeded;
        assert_eq!(
            PlanResult::new(&plan, vec![outcome(1, s())]),
            Err(ResultError::ItemMismatch)
        );
        assert_eq!(
            PlanResult::new(&plan, vec![outcome(1, s()), outcome(1, s())]),
            Err(ResultError::ItemMismatch)
        );
        assert_eq!(
            PlanResult::new(
                &plan,
                vec![outcome(1, s()), outcome(2, s()), outcome(3, s())]
            ),
            Err(ResultError::ItemMismatch)
        );
    }
}

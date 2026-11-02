//! Mensagens do protocolo. Tipadas e versionadas; nunca linhas de comando.

use klyn_core::plan::{ItemOutcome, Plan, PlanId};
use serde::{Deserialize, Serialize};

/// Incrementar a cada mudança incompatível. O helper recusa versões diferentes.
pub const PROTOCOL_VERSION: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u16,
    /// Usuário dono do perfil sobre o qual as políticas decidem (ex.: `terra`). O helper
    /// confere com a identidade do cliente do pipe; este campo sozinho não é prova.
    pub requesting_user: String,
    /// PID do app, para a política recusar encerrar o próprio processo.
    pub client_pid: u32,
    pub plan: Plan,
    /// Itens que o usuário confirmou de forma reforçada.
    pub strongly_confirmed: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Response {
    /// O plano foi recusado antes de qualquer execução; nada foi alterado.
    Rejected {
        plan_id: Option<PlanId>,
        reason: RejectReason,
    },
    /// Resultado item a item (inclui falhas).
    Completed {
        plan_id: PlanId,
        items: Vec<ItemOutcome>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum RejectReason {
    UnsupportedVersion {
        got: u16,
        expected: u16,
    },
    /// Itens recusados pelas políticas.
    PolicyDenied {
        item_ids: Vec<u32>,
    },
    /// Itens que precisam de confirmação reforçada e não a têm.
    NeedsStrongConfirmation {
        item_ids: Vec<u32>,
    },
    /// O usuário informado no pedido não é o dono do processo que iniciou o auxiliar.
    IdentityMismatch,
    Malformed,
}

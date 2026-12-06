//! Diário de operações: registro append-only do que o Klyn alterou (ou tentou alterar).
//! O banco recusa UPDATE e DELETE por gatilhos; a única escrita é `append`.

use crate::{Result, Store};
use klyn_core::plan::{ApprovedPlan, ItemStatus, PlanResult};
use rusqlite::params;
use serde::{Deserialize, Serialize};

pub(crate) const MIGRATION: &str = "
CREATE TABLE journal (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    recorded_at_ms   INTEGER NOT NULL,
    plan_id          INTEGER NOT NULL,
    item_id          INTEGER NOT NULL,
    operation_kind   TEXT    NOT NULL,
    target           TEXT    NOT NULL,
    status           TEXT    NOT NULL CHECK (status IN ('succeeded','skipped','failed')),
    failure_kind     TEXT,
    detail           TEXT
) STRICT;

CREATE TRIGGER journal_no_update BEFORE UPDATE ON journal
BEGIN SELECT RAISE(ABORT, 'o diário é append-only: UPDATE não é permitido'); END;

CREATE TRIGGER journal_no_delete BEFORE DELETE ON journal
BEGIN SELECT RAISE(ABORT, 'o diário é append-only: DELETE não é permitido'); END;
";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: i64,
    pub recorded_at_ms: i64,
    pub plan_id: u64,
    pub item_id: u32,
    pub operation_kind: String,
    pub target: String,
    /// `succeeded`, `skipped` ou `failed`.
    pub status: String,
    pub failure_kind: Option<String>,
    pub detail: Option<String>,
}

impl Store {
    /// Registra, numa única transação, o resultado de cada item de um plano executado.
    /// Retorna quantas linhas foram gravadas.
    pub fn journal_record(
        &mut self,
        plan: &ApprovedPlan,
        result: &PlanResult,
        recorded_at_ms: i64,
    ) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut written = 0;
        for outcome in result.items() {
            let Some(item) = plan.plan().items().iter().find(|i| i.id == outcome.item_id) else {
                continue;
            };
            let (status, failure_kind, detail) = match &outcome.status {
                ItemStatus::Succeeded => ("succeeded", None, None),
                ItemStatus::Skipped => ("skipped", None, None),
                ItemStatus::Failed { kind, detail } => {
                    ("failed", Some(format!("{kind:?}")), detail.clone())
                }
            };
            tx.execute(
                "INSERT INTO journal
                 (recorded_at_ms, plan_id, item_id, operation_kind, target, status, failure_kind, detail)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    recorded_at_ms,
                    result.plan_id().0 as i64,
                    outcome.item_id,
                    item.operation.kind(),
                    item.operation.target(),
                    status,
                    failure_kind,
                    detail,
                ],
            )?;
            written += 1;
        }
        tx.commit()?;
        Ok(written)
    }

    /// Registra um evento que não vem de um plano (restaurar da quarentena, apagar no fim do
    /// prazo). Usa `plan_id` 0 e `item_id` 0; `kind` é um nome estável como `quarantine_restore`.
    /// `status` é `succeeded`, `skipped` ou `failed`; qualquer outro valor é recusado.
    pub fn journal_event(
        &self,
        recorded_at_ms: i64,
        kind: &str,
        target: &str,
        status: &str,
        detail: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO journal
             (recorded_at_ms, plan_id, item_id, operation_kind, target, status, failure_kind, detail)
             VALUES (?1, 0, 0, ?2, ?3, ?4, NULL, ?5)",
            params![recorded_at_ms, kind, target, status, detail],
        )?;
        Ok(())
    }

    /// Lê o diário em ordem crescente de id, a partir de `after_id` (exclusivo).
    /// Use o último id recebido para paginar; serve também para exportação.
    pub fn journal_entries(&self, after_id: i64, limit: u32) -> Result<Vec<JournalEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, recorded_at_ms, plan_id, item_id, operation_kind, target,
                    status, failure_kind, detail
             FROM journal WHERE id > ?1 ORDER BY id ASC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![after_id, limit], |r| {
            Ok(JournalEntry {
                id: r.get(0)?,
                recorded_at_ms: r.get(1)?,
                plan_id: r.get::<_, i64>(2)? as u64,
                item_id: r.get(3)?,
                operation_kind: r.get(4)?,
                target: r.get(5)?,
                status: r.get(6)?,
                failure_kind: r.get(7)?,
                detail: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// As `limit` entradas mais recentes, da mais nova para a mais antiga (atividade recente).
    pub fn journal_recent(&self, limit: u32) -> Result<Vec<JournalEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, recorded_at_ms, plan_id, item_id, operation_kind, target,
                    status, failure_kind, detail
             FROM journal ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok(JournalEntry {
                id: r.get(0)?,
                recorded_at_ms: r.get(1)?,
                plan_id: r.get::<_, i64>(2)? as u64,
                item_id: r.get(3)?,
                operation_kind: r.get(4)?,
                target: r.get(5)?,
                status: r.get(6)?,
                failure_kind: r.get(7)?,
                detail: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// Todas as entradas, para exportação completa.
    pub fn journal_export(&self) -> Result<Vec<JournalEntry>> {
        let mut all = Vec::new();
        let mut after = 0;
        loop {
            let page = self.journal_entries(after, 500)?;
            let Some(last) = page.last() else { break };
            after = last.id;
            all.extend(page);
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_core::plan::{
        FailureKind, ItemOutcome, Operation, Plan, PlanId, PlanItem, PlanResult,
    };
    use klyn_core::policy::{Policy, PolicyContext};

    fn approved() -> ApprovedPlan {
        let items = vec![
            PlanItem {
                id: 1,
                operation: Operation::EndProcess {
                    pid: 900,
                    image_name: "notepad.exe".into(),
                },
            },
            PlanItem {
                id: 2,
                operation: Operation::EndProcess {
                    pid: 901,
                    image_name: "calc.exe".into(),
                },
            },
        ];
        let policy = Policy::new(PolicyContext {
            current_user: "terra".into(),
            own_pid: 1,
        });
        Plan::new(PlanId(7), items)
            .and_then(|p| p.approve(&policy, &[]).map_err(|_| unreachable!()))
            .unwrap_or_else(|_| unreachable!())
    }

    fn result(plan: &ApprovedPlan) -> PlanResult {
        PlanResult::new(
            plan,
            vec![
                ItemOutcome {
                    item_id: 1,
                    status: ItemStatus::Succeeded,
                },
                ItemOutcome {
                    item_id: 2,
                    status: ItemStatus::Failed {
                        kind: FailureKind::AccessDenied,
                        detail: Some("negado".into()),
                    },
                },
            ],
        )
        .unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn records_events_outside_plans_and_rejects_bad_status() -> Result<()> {
        let s = Store::open_in_memory()?;
        s.journal_event(5, "quarantine_restore", "C:\\t\\a", "succeeded", None)?;
        s.journal_event(6, "quarantine_purge", "C:\\q\\1", "failed", Some("em uso"))?;
        assert!(s.journal_event(7, "x", "y", "banana", None).is_err());
        let e = s.journal_export()?;
        assert_eq!(e.len(), 2);
        assert_eq!((e[0].plan_id, e[0].item_id), (0, 0));
        assert_eq!(e[1].detail.as_deref(), Some("em uso"));
        Ok(())
    }

    #[test]
    fn records_one_row_per_item() -> Result<()> {
        let mut s = Store::open_in_memory()?;
        let plan = approved();
        assert_eq!(s.journal_record(&plan, &result(&plan), 1000)?, 2);
        let e = s.journal_export()?;
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].status, "succeeded");
        assert_eq!(e[0].target, "notepad.exe (pid 900)");
        assert_eq!(e[1].status, "failed");
        assert_eq!(e[1].failure_kind.as_deref(), Some("AccessDenied"));
        assert_eq!(e[1].plan_id, 7);
        Ok(())
    }

    #[test]
    fn recent_returns_newest_first_and_respects_limit() -> Result<()> {
        let mut s = Store::open_in_memory()?;
        let plan = approved();
        s.journal_record(&plan, &result(&plan), 1000)?;
        let recent = s.journal_recent(1)?;
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].item_id, 2);
        assert_eq!(s.journal_recent(10)?.len(), 2);
        Ok(())
    }

    #[test]
    fn journal_rejects_update_and_delete() -> Result<()> {
        let mut s = Store::open_in_memory()?;
        let plan = approved();
        s.journal_record(&plan, &result(&plan), 1000)?;
        assert!(s
            .conn
            .execute("UPDATE journal SET status = 'succeeded'", [])
            .is_err());
        assert!(s.conn.execute("DELETE FROM journal", []).is_err());
        Ok(())
    }

    #[test]
    fn pagination_walks_all_entries() -> Result<()> {
        let mut s = Store::open_in_memory()?;
        let plan = approved();
        s.journal_record(&plan, &result(&plan), 1)?;
        s.journal_record(&plan, &result(&plan), 2)?;
        let first = s.journal_entries(0, 3)?;
        assert_eq!(first.len(), 3);
        let rest = s.journal_entries(first[2].id, 3)?;
        assert_eq!(rest.len(), 1);
        assert_eq!(s.journal_export()?.len(), 4);
        Ok(())
    }
}

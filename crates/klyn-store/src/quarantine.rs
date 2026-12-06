//! Registro da quarentena: o que o Klyn guardou, de onde veio e até quando pode ser restaurado.
//! Diferente do diário, estas linhas mudam de estado (guardado, restaurado, apagado).

use crate::{Result, Store};
use rusqlite::params;
use serde::{Deserialize, Serialize};

pub(crate) const MIGRATION: &str = "
CREATE TABLE quarantine (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at_ms  INTEGER NOT NULL,
    category       TEXT    NOT NULL,
    original_path  TEXT    NOT NULL,
    stored_path    TEXT    NOT NULL,
    is_dir         INTEGER NOT NULL CHECK (is_dir IN (0,1)),
    size_bytes     INTEGER NOT NULL,
    state          TEXT    NOT NULL DEFAULT 'stored'
                   CHECK (state IN ('stored','restored','purged'))
) STRICT;
CREATE INDEX quarantine_state ON quarantine (state, created_at_ms);
";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineRecord {
    pub id: i64,
    pub created_at_ms: i64,
    pub category: String,
    pub original_path: String,
    pub stored_path: String,
    pub is_dir: bool,
    pub size_bytes: i64,
    /// `stored`, `restored` ou `purged`.
    pub state: String,
}

/// Dados de um item que acabou de ser guardado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewQuarantine<'a> {
    pub created_at_ms: i64,
    pub category: &'a str,
    pub original_path: &'a str,
    pub stored_path: &'a str,
    pub is_dir: bool,
    pub size_bytes: i64,
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<QuarantineRecord> {
    Ok(QuarantineRecord {
        id: r.get(0)?,
        created_at_ms: r.get(1)?,
        category: r.get(2)?,
        original_path: r.get(3)?,
        stored_path: r.get(4)?,
        is_dir: r.get::<_, i64>(5)? == 1,
        size_bytes: r.get(6)?,
        state: r.get(7)?,
    })
}

const COLS: &str =
    "id, created_at_ms, category, original_path, stored_path, is_dir, size_bytes, state";

impl Store {
    /// Reserva o registro **antes** de mexer no disco: o id vira o nome da pasta na quarentena.
    pub fn quarantine_add(&self, n: &NewQuarantine<'_>) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO quarantine
             (created_at_ms, category, original_path, stored_path, is_dir, size_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                n.created_at_ms,
                n.category,
                n.original_path,
                n.stored_path,
                i64::from(n.is_dir),
                n.size_bytes
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Completa a reserva depois que o item foi movido.
    pub fn quarantine_finish(
        &self,
        id: i64,
        stored_path: &str,
        is_dir: bool,
        size_bytes: i64,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE quarantine SET stored_path = ?2, is_dir = ?3, size_bytes = ?4 WHERE id = ?1",
            params![id, stored_path, i64::from(is_dir), size_bytes],
        )?;
        Ok(())
    }

    /// Descarta uma reserva cujo item não chegou a ser movido. Só apaga reservas ainda vazias
    /// (sem destino gravado): nunca o registro de algo que está de fato guardado.
    pub fn quarantine_discard(&self, id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM quarantine WHERE id = ?1 AND stored_path = ''",
            params![id],
        )?;
        Ok(())
    }

    pub fn quarantine_set_state(&self, id: i64, state: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE quarantine SET state = ?2 WHERE id = ?1",
            params![id, state],
        )?;
        Ok(())
    }

    pub fn quarantine_get(&self, id: i64) -> Result<Option<QuarantineRecord>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {COLS} FROM quarantine WHERE id = ?1"),
                params![id],
                row,
            )
            .optional()?)
    }

    /// Itens guardados, do mais recente para o mais antigo.
    pub fn quarantine_stored(&self) -> Result<Vec<QuarantineRecord>> {
        let mut st = self.conn.prepare(&format!(
            "SELECT {COLS} FROM quarantine WHERE state = 'stored' ORDER BY created_at_ms DESC, id DESC"
        ))?;
        let rows = st.query_map([], row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Itens guardados criados em `cutoff_ms` ou antes: já passaram do prazo.
    pub fn quarantine_expired(&self, cutoff_ms: i64) -> Result<Vec<QuarantineRecord>> {
        let mut st = self.conn.prepare(&format!(
            "SELECT {COLS} FROM quarantine WHERE state = 'stored' AND created_at_ms <= ?1
             ORDER BY created_at_ms"
        ))?;
        let rows = st.query_map(params![cutoff_ms], row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(s: &Store, at: i64, path: &str) -> i64 {
        s.quarantine_add(&NewQuarantine {
            created_at_ms: at,
            category: "user_temp",
            original_path: path,
            stored_path: "",
            is_dir: false,
            size_bytes: 10,
        })
        .unwrap()
    }

    #[test]
    fn lifecycle_stored_then_restored_leaves_the_active_list() {
        let s = Store::open_in_memory().unwrap();
        let id = add(&s, 100, "C:\\t\\a");
        s.quarantine_finish(id, "C:\\q\\1\\a", false, 10).unwrap();
        assert_eq!(s.quarantine_stored().unwrap().len(), 1);
        s.quarantine_set_state(id, "restored").unwrap();
        assert!(s.quarantine_stored().unwrap().is_empty());
        assert_eq!(s.quarantine_get(id).unwrap().unwrap().state, "restored");
    }

    #[test]
    fn expired_returns_only_stored_items_older_than_the_cutoff() {
        let s = Store::open_in_memory().unwrap();
        let old = add(&s, 100, "a");
        let _new = add(&s, 900, "b");
        let done = add(&s, 50, "c");
        s.quarantine_set_state(done, "purged").unwrap();
        let exp = s.quarantine_expired(500).unwrap();
        assert_eq!(exp.iter().map(|r| r.id).collect::<Vec<_>>(), vec![old]);
    }

    #[test]
    fn discard_removes_only_unfinished_reservations() {
        let s = Store::open_in_memory().unwrap();
        let open = add(&s, 1, "a");
        let done = add(&s, 2, "b");
        s.quarantine_finish(done, "C:\\q\\2\\b", true, 5).unwrap();
        s.quarantine_discard(open).unwrap();
        s.quarantine_discard(done).unwrap();
        assert!(s.quarantine_get(open).unwrap().is_none());
        let kept = s.quarantine_get(done).unwrap().unwrap();
        assert!(kept.is_dir && kept.size_bytes == 5);
    }

    #[test]
    fn invalid_state_is_rejected_by_the_database() {
        let s = Store::open_in_memory().unwrap();
        let id = add(&s, 1, "a");
        assert!(s.quarantine_set_state(id, "banana").is_err());
    }
}

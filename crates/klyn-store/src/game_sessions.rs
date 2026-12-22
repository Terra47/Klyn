//! Relatórios de sessão de jogo. O resumo é guardado em texto (`SessionSummary::encode`); o
//! banco só conhece os tempos e o texto. Mantém os mais recentes e apaga o resto.

use crate::{Result, Store};
use rusqlite::params;

pub(crate) const MIGRATION: &str = "
CREATE TABLE game_sessions (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    started_ms INTEGER NOT NULL,
    ended_ms   INTEGER NOT NULL,
    summary    TEXT    NOT NULL
) STRICT;
";

/// Quantos relatórios ficam guardados.
const KEEP: i64 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameSessionRow {
    pub id: i64,
    pub started_ms: i64,
    pub ended_ms: i64,
    pub summary: String,
}

impl Store {
    pub fn game_session_add(&self, started_ms: i64, ended_ms: i64, summary: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO game_sessions (started_ms, ended_ms, summary) VALUES (?1, ?2, ?3)",
            params![started_ms, ended_ms, summary],
        )?;
        self.conn.execute(
            "DELETE FROM game_sessions WHERE id NOT IN
             (SELECT id FROM game_sessions ORDER BY started_ms DESC, id DESC LIMIT ?1)",
            params![KEEP],
        )?;
        Ok(())
    }

    /// Do mais recente ao mais antigo.
    pub fn game_sessions_list(&self) -> Result<Vec<GameSessionRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, started_ms, ended_ms, summary FROM game_sessions
             ORDER BY started_ms DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(GameSessionRow {
                id: r.get(0)?,
                started_ms: r.get(1)?,
                ended_ms: r.get(2)?,
                summary: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn game_session_delete(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM game_sessions WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn game_sessions_clear(&self) -> Result<()> {
        self.conn.execute("DELETE FROM game_sessions", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_list_delete_and_keep_only_the_latest() -> Result<()> {
        let s = Store::open_in_memory()?;
        for i in 0..(KEEP + 5) {
            s.game_session_add(i * 1000, i * 1000 + 500, "v1\n")?;
        }
        let rows = s.game_sessions_list()?;
        assert_eq!(rows.len() as i64, KEEP);
        assert_eq!(rows[0].started_ms, (KEEP + 4) * 1000);
        s.game_session_delete(rows[0].id)?;
        assert_eq!(s.game_sessions_list()?.len() as i64, KEEP - 1);
        s.game_sessions_clear()?;
        assert!(s.game_sessions_list()?.is_empty());
        Ok(())
    }
}

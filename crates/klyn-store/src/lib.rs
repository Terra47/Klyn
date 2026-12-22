//! Persistência local em SQLite: configurações e (nas próximas fases) diário e histórico.

mod game_sessions;
mod journal;
mod metrics;
mod quarantine;
mod service_prev;
pub use game_sessions::GameSessionRow;
pub use journal::JournalEntry;
pub use quarantine::{NewQuarantine, QuarantineRecord};
pub use service_prev::ServicePrev;

use rusqlite::{params, Connection, OptionalExtension};
use rusqlite_migration::{Migrations, M};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("erro no banco de dados: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("erro nas migrações: {0}")]
    Migration(#[from] rusqlite_migration::Error),
}

pub type Result<T> = std::result::Result<T, StoreError>;

fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(
            "CREATE TABLE settings (
            key   TEXT PRIMARY KEY NOT NULL,
            value TEXT NOT NULL
        ) STRICT;",
        ),
        M::up(journal::MIGRATION),
        M::up(metrics::MIGRATION),
        M::up(quarantine::MIGRATION),
        M::up(service_prev::MIGRATION),
        M::up(game_sessions::MIGRATION),
    ])
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrations().to_latest(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_valid() {
        migrations().validate().expect("migrações válidas");
    }

    #[test]
    fn missing_setting_is_none() -> Result<()> {
        let s = Store::open_in_memory()?;
        assert_eq!(s.get_setting("x")?, None);
        Ok(())
    }

    #[test]
    fn set_then_get_and_overwrite() -> Result<()> {
        let s = Store::open_in_memory()?;
        s.set_setting("theme", "dark")?;
        assert_eq!(s.get_setting("theme")?.as_deref(), Some("dark"));
        s.set_setting("theme", "light")?;
        assert_eq!(s.get_setting("theme")?.as_deref(), Some("light"));
        Ok(())
    }

    #[test]
    fn persists_across_reopen() -> Result<()> {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("klyn.db");
        Store::open(&path)?.set_setting("lang", "pt-BR")?;
        assert_eq!(
            Store::open(&path)?.get_setting("lang")?.as_deref(),
            Some("pt-BR")
        );
        Ok(())
    }
}

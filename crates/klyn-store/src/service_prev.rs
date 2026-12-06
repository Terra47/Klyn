//! Estado anterior dos serviços que o Klyn alterou, para poder devolver ao que era.
//! Guarda só o PRIMEIRO estado visto: alterar duas vezes não perde o original.

use crate::{Result, Store};
use rusqlite::{params, OptionalExtension};

pub(crate) const MIGRATION: &str = "
CREATE TABLE service_prev (
    name          TEXT PRIMARY KEY NOT NULL,
    previous_mode TEXT NOT NULL CHECK (previous_mode IN ('automatic','manual','disabled')),
    changed_at_ms INTEGER NOT NULL
) STRICT;
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServicePrev {
    pub name: String,
    pub previous_mode: String,
    pub changed_at_ms: i64,
}

impl Store {
    /// Guarda o estado anterior se ainda não houver um (o original vale mais que o intermediário).
    pub fn service_prev_save(&self, name: &str, mode: &str, now_ms: i64) -> Result<()> {
        // `OR IGNORE` também engoliria a violação do CHECK; por isso o valor é validado aqui.
        if !matches!(mode, "automatic" | "manual" | "disabled") {
            return Err(
                rusqlite::Error::InvalidParameterName(format!("modo inválido: {mode}")).into(),
            );
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO service_prev (name, previous_mode, changed_at_ms)
             VALUES (?1, ?2, ?3)",
            params![name.to_lowercase(), mode, now_ms],
        )?;
        Ok(())
    }

    pub fn service_prev_get(&self, name: &str) -> Result<Option<ServicePrev>> {
        Ok(self
            .conn
            .query_row(
                "SELECT name, previous_mode, changed_at_ms FROM service_prev WHERE name = ?1",
                params![name.to_lowercase()],
                |r| {
                    Ok(ServicePrev {
                        name: r.get(0)?,
                        previous_mode: r.get(1)?,
                        changed_at_ms: r.get(2)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn service_prev_list(&self) -> Result<Vec<ServicePrev>> {
        let mut stmt = self
            .conn
            .prepare("SELECT name, previous_mode, changed_at_ms FROM service_prev ORDER BY name")?;
        let rows = stmt.query_map([], |r| {
            Ok(ServicePrev {
                name: r.get(0)?,
                previous_mode: r.get(1)?,
                changed_at_ms: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// O serviço voltou ao estado salvo: esquece o registro.
    pub fn service_prev_clear(&self, name: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM service_prev WHERE name = ?1",
            params![name.to_lowercase()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::Store;

    #[test]
    fn keeps_the_first_state_and_clears_on_restore() {
        let s = Store::open_in_memory().unwrap();
        s.service_prev_save("Spooler", "automatic", 1).unwrap();
        s.service_prev_save("spooler", "disabled", 2).unwrap();
        let p = s.service_prev_get("SPOOLER").unwrap().unwrap();
        assert_eq!(p.previous_mode, "automatic");
        assert_eq!(s.service_prev_list().unwrap().len(), 1);
        assert!(s.service_prev_save("x", "banana", 3).is_err());
        s.service_prev_clear("spooler").unwrap();
        assert!(s.service_prev_get("spooler").unwrap().is_none());
    }
}

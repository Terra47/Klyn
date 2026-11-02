//! Histórico agregado por minuto (média, máximo, p95) com retenção.

use crate::{Result, Store};
use klyn_core::history::MinuteStat;
use rusqlite::params;

pub(crate) const MIGRATION: &str = "
CREATE TABLE metrics_minute (
    metric          TEXT    NOT NULL,
    minute_start_ms INTEGER NOT NULL,
    avg             REAL    NOT NULL,
    max             REAL    NOT NULL,
    p95             REAL    NOT NULL,
    samples         INTEGER NOT NULL,
    PRIMARY KEY (metric, minute_start_ms)
) STRICT;
";

impl Store {
    /// Grava o resumo de um minuto para a métrica indicada (ex.: `cpu`). Se o minuto já existe,
    /// só é substituído por um resumo com ao menos o mesmo número de amostras (um stream
    /// reiniciado no meio do minuto não apaga o resumo mais completo).
    pub fn metrics_record(&self, metric: &str, stat: &MinuteStat) -> Result<()> {
        self.conn.execute(
            "INSERT INTO metrics_minute (metric, minute_start_ms, avg, max, p95, samples)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(metric, minute_start_ms) DO UPDATE SET
               avg = excluded.avg, max = excluded.max, p95 = excluded.p95,
               samples = excluded.samples
             WHERE excluded.samples >= metrics_minute.samples",
            params![
                metric,
                stat.minute_start_ms,
                stat.avg,
                stat.max,
                stat.p95,
                stat.samples
            ],
        )?;
        Ok(())
    }

    /// Resumos de `from_ms` (inclusive) até `to_ms` (exclusive), do mais antigo ao mais novo.
    pub fn metrics_range(&self, metric: &str, from_ms: i64, to_ms: i64) -> Result<Vec<MinuteStat>> {
        let mut stmt = self.conn.prepare(
            "SELECT minute_start_ms, avg, max, p95, samples FROM metrics_minute
             WHERE metric = ?1 AND minute_start_ms >= ?2 AND minute_start_ms < ?3
             ORDER BY minute_start_ms",
        )?;
        let rows = stmt.query_map(params![metric, from_ms, to_ms], |r| {
            Ok(MinuteStat {
                minute_start_ms: r.get(0)?,
                avg: r.get(1)?,
                max: r.get(2)?,
                p95: r.get(3)?,
                samples: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Apaga resumos anteriores a `before_ms` (retenção). Retorna quantas linhas removeu.
    pub fn metrics_prune(&self, before_ms: i64) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM metrics_minute WHERE minute_start_ms < ?1",
            params![before_ms],
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(minute: i64, avg: f64) -> MinuteStat {
        MinuteStat {
            minute_start_ms: minute * 60_000,
            avg,
            max: avg + 1.0,
            p95: avg + 0.5,
            samples: 60,
        }
    }

    #[test]
    fn record_range_and_replace() {
        let s = Store::open_in_memory().unwrap();
        s.metrics_record("cpu", &stat(1, 10.0)).unwrap();
        s.metrics_record("cpu", &stat(2, 20.0)).unwrap();
        s.metrics_record("ram", &stat(1, 50.0)).unwrap();
        s.metrics_record("cpu", &stat(2, 25.0)).unwrap(); // substitui
        let cpu = s.metrics_range("cpu", 0, 10 * 60_000).unwrap();
        assert_eq!(cpu.len(), 2);
        assert_eq!(cpu[1].avg, 25.0);
        assert_eq!(s.metrics_range("ram", 0, 10 * 60_000).unwrap().len(), 1);
    }

    #[test]
    fn a_thinner_summary_does_not_replace_a_fuller_one() {
        let s = Store::open_in_memory().unwrap();
        s.metrics_record("cpu", &stat(1, 10.0)).unwrap(); // 60 amostras
        let thin = MinuteStat {
            samples: 12,
            ..stat(1, 99.0)
        };
        s.metrics_record("cpu", &thin).unwrap();
        let rows = s.metrics_range("cpu", 0, 10 * 60_000).unwrap();
        assert_eq!(rows[0].avg, 10.0);
        assert_eq!(rows[0].samples, 60);
    }

    #[test]
    fn prune_removes_only_old_rows() {
        let s = Store::open_in_memory().unwrap();
        for m in 0..5 {
            s.metrics_record("cpu", &stat(m, 1.0)).unwrap();
        }
        assert_eq!(s.metrics_prune(3 * 60_000).unwrap(), 3);
        let left = s.metrics_range("cpu", 0, i64::MAX).unwrap();
        assert_eq!(left.len(), 2);
        assert_eq!(left[0].minute_start_ms, 3 * 60_000);
    }
}

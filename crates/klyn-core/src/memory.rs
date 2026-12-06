//! Avaliação de pressão de memória, com regra e limite explícitos.
//!
//! "Memória em uso alta" sozinha NÃO indica problema: o Windows usa a RAM livre como cache
//! (standby) e a devolve na hora que um programa pede. Falta real de memória aparece quando o
//! sistema não consegue mais garantir o que foi prometido (commit perto do limite) ou quando a
//! memória disponível é pouca E o sistema está lendo muito da paginação (hard faults).
//! Lógica pura: quem mede fica fora do núcleo.

/// Commit (promessa de memória) a partir do qual o sistema está perto de recusar alocações.
pub const COMMIT_HIGH_PERCENT: f64 = 90.0;
/// Commit a partir do qual a situação é considerada crítica.
pub const COMMIT_CRITICAL_PERCENT: f64 = 95.0;
/// Memória disponível (livre + standby) abaixo deste percentual do total é considerada baixa.
pub const LOW_AVAILABLE_PERCENT: f64 = 10.0;
/// Leitura de páginas da paginação por segundo acima da qual há paginação intensa.
pub const HEAVY_PAGING_PAGES_PER_SEC: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemoryInputs {
    pub physical_total: u64,
    /// Livre + standby: o que o sistema pode entregar a um programa na hora.
    pub available: u64,
    pub commit_total: u64,
    pub commit_limit: u64,
    /// Páginas lidas da paginação por segundo; `None` se ainda não há duas leituras.
    pub pages_input_per_sec: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Nenhuma regra atingida.
    Healthy,
    /// Uma regra atingida: vale acompanhar.
    Watch,
    /// Falta real de memória.
    Pressure,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reason {
    /// Commit alto, em % do limite.
    CommitHigh(f64),
    /// Memória disponível baixa, em % do total.
    LowAvailable(f64),
    /// Paginação intensa, em páginas lidas por segundo.
    HeavyPaging(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    pub level: Level,
    pub reasons: Vec<Reason>,
    pub commit_percent: Option<f64>,
    pub available_percent: Option<f64>,
}

fn percent(part: u64, whole: u64) -> Option<f64> {
    (whole > 0).then(|| (part as f64 / whole as f64 * 100.0).clamp(0.0, 100.0))
}

pub fn assess(i: &MemoryInputs) -> Assessment {
    let commit = percent(i.commit_total, i.commit_limit);
    let available = percent(i.available, i.physical_total);
    let paging = i.pages_input_per_sec.filter(|v| v.is_finite());

    let mut reasons = Vec::new();
    let commit_high = commit.is_some_and(|c| c >= COMMIT_HIGH_PERCENT);
    let commit_critical = commit.is_some_and(|c| c >= COMMIT_CRITICAL_PERCENT);
    let low_available = available.is_some_and(|a| a < LOW_AVAILABLE_PERCENT);
    let heavy_paging = paging.is_some_and(|p| p > HEAVY_PAGING_PAGES_PER_SEC);

    if let (true, Some(c)) = (commit_high, commit) {
        reasons.push(Reason::CommitHigh(c));
    }
    if let (true, Some(a)) = (low_available, available) {
        reasons.push(Reason::LowAvailable(a));
    }
    if let (true, Some(p)) = (heavy_paging, paging) {
        reasons.push(Reason::HeavyPaging(p));
    }

    let level = if commit_critical || (low_available && heavy_paging) {
        Level::Pressure
    } else if reasons.is_empty() {
        Level::Healthy
    } else {
        Level::Watch
    };
    Assessment {
        level,
        reasons,
        commit_percent: commit,
        available_percent: available,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    fn base() -> MemoryInputs {
        MemoryInputs {
            physical_total: 16 * GB,
            available: 8 * GB,
            commit_total: 10 * GB,
            commit_limit: 20 * GB,
            pages_input_per_sec: Some(0.0),
        }
    }

    #[test]
    fn high_used_memory_alone_is_healthy() {
        // 90 % "em uso" (só 10 % livre+standby seria pressão; aqui há 20 % disponível)
        let i = MemoryInputs {
            available: 3 * GB + GB / 5,
            ..base()
        };
        assert_eq!(assess(&i).level, Level::Healthy);
    }

    #[test]
    fn low_available_without_paging_is_only_watch() {
        let i = MemoryInputs {
            available: GB,
            ..base()
        };
        let a = assess(&i);
        assert_eq!(a.level, Level::Watch);
        assert!(matches!(a.reasons[..], [Reason::LowAvailable(_)]));
    }

    #[test]
    fn low_available_with_heavy_paging_is_pressure() {
        let i = MemoryInputs {
            available: GB,
            pages_input_per_sec: Some(500.0),
            ..base()
        };
        assert_eq!(assess(&i).level, Level::Pressure);
    }

    #[test]
    fn commit_thresholds() {
        let at = |c: u64| {
            assess(&MemoryInputs {
                commit_total: c,
                ..base()
            })
            .level
        };
        assert_eq!(at(17 * GB), Level::Healthy); // 85 %
        assert_eq!(at(18 * GB), Level::Watch); // 90 %
        assert_eq!(at(19 * GB), Level::Pressure); // 95 %
    }

    #[test]
    fn unknown_paging_never_triggers_pressure() {
        let i = MemoryInputs {
            available: GB,
            pages_input_per_sec: None,
            ..base()
        };
        assert_eq!(assess(&i).level, Level::Watch);
    }

    #[test]
    fn zero_totals_do_not_panic_or_invent_values() {
        let i = MemoryInputs {
            physical_total: 0,
            available: 0,
            commit_total: 0,
            commit_limit: 0,
            pages_input_per_sec: Some(f64::NAN),
        };
        let a = assess(&i);
        assert_eq!(a.level, Level::Healthy);
        assert_eq!(a.commit_percent, None);
        assert_eq!(a.available_percent, None);
    }
}

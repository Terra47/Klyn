//! Saúde da bateria: desgaste calculado da capacidade projetada contra a capacidade
//! atual de carga completa, como o fabricante e o Windows informam. Sem estimativas.

/// Desgaste de 0 a 100 (%). `None` se faltar algum dado ou se os valores forem absurdos
/// (zero, ou carga completa maior que o dobro do projetado).
pub fn wear_percent(design_mwh: Option<u64>, full_mwh: Option<u64>) -> Option<u32> {
    let (d, f) = (design_mwh?, full_mwh?);
    if d == 0 || f == 0 || f > d.saturating_mul(2) {
        return None;
    }
    if f >= d {
        return Some(0);
    }
    Some((((d - f) as f64 / d as f64) * 100.0).round() as u32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// Desgaste a partir de 40%: a bateria já dura bem menos que quando nova.
    WornOut,
}

pub const WEAR_WARN_PERCENT: u32 = 40;

pub fn assess(wear: Option<u32>) -> Vec<Note> {
    match wear {
        Some(w) if w >= WEAR_WARN_PERCENT => vec![Note::WornOut],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_wear() {
        assert_eq!(wear_percent(Some(50_000), Some(40_000)), Some(20));
        assert_eq!(wear_percent(Some(50_000), Some(50_000)), Some(0));
        assert_eq!(wear_percent(Some(50_000), Some(52_000)), Some(0));
    }

    #[test]
    fn rejects_missing_or_absurd() {
        assert_eq!(wear_percent(None, Some(1)), None);
        assert_eq!(wear_percent(Some(0), Some(1)), None);
        assert_eq!(wear_percent(Some(10), Some(0)), None);
        assert_eq!(wear_percent(Some(10), Some(100)), None);
    }

    #[test]
    fn warns_from_forty() {
        assert!(assess(Some(39)).is_empty());
        assert_eq!(assess(Some(40)), vec![Note::WornOut]);
        assert!(assess(None).is_empty());
    }
}

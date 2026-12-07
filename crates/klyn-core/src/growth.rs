//! Crescimento do uso do disco: projeção até encher e pastas que mais cresceram entre duas
//! varreduras. Só calcula sobre medições reais; sem dados suficientes, não projeta nada.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UsedPoint {
    pub at_ms: i64,
    pub used_bytes: f64,
}

const DAY_MS: f64 = 86_400_000.0;
/// Mínimo de medições e de dias cobertos para falar em tendência.
pub const MIN_POINTS: usize = 6;
pub const MIN_SPAN_DAYS: f64 = 3.0;

/// Bytes por dia pela reta que melhor se ajusta (mínimos quadrados); `None` se houver poucos
/// dados ou o período for curto demais para dizer algo.
pub fn growth_per_day(points: &[UsedPoint]) -> Option<f64> {
    if points.len() < MIN_POINTS {
        return None;
    }
    let first = points.first()?.at_ms;
    let last = points.last()?.at_ms;
    if ((last - first) as f64) / DAY_MS < MIN_SPAN_DAYS {
        return None;
    }
    let n = points.len() as f64;
    let xs: Vec<f64> = points
        .iter()
        .map(|p| (p.at_ms - first) as f64 / DAY_MS)
        .collect();
    let mean_x = xs.iter().sum::<f64>() / n;
    let mean_y = points.iter().map(|p| p.used_bytes).sum::<f64>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (x, p) in xs.iter().zip(points) {
        num += (x - mean_x) * (p.used_bytes - mean_y);
        den += (x - mean_x) * (x - mean_x);
    }
    (den > 0.0).then(|| num / den)
}

/// Dias até o disco encher, mantido o ritmo. `None` se não cresce ou faltam dados.
pub fn days_until_full(points: &[UsedPoint], total_bytes: f64) -> Option<f64> {
    let slope = growth_per_day(points)?;
    if slope <= 0.0 {
        return None;
    }
    let used = points.last()?.used_bytes;
    Some(((total_bytes - used) / slope).max(0.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolderGrowth {
    pub path: String,
    pub bytes: u64,
    pub previous_bytes: u64,
}

/// Pastas que aparecem nas duas varreduras e cresceram pelo menos `min_bytes`, as que mais
/// cresceram primeiro. Pasta que só existe numa das varreduras fica de fora: não dá para comparar.
pub fn folder_growth(
    previous: &[(String, u64)],
    current: &[(String, u64)],
    min_bytes: u64,
) -> Vec<FolderGrowth> {
    let mut out: Vec<FolderGrowth> = current
        .iter()
        .filter_map(|(path, bytes)| {
            let (_, prev) = previous
                .iter()
                .find(|(p, _)| p.eq_ignore_ascii_case(path))?;
            (bytes.saturating_sub(*prev) >= min_bytes).then(|| FolderGrowth {
                path: path.clone(),
                bytes: *bytes,
                previous_bytes: *prev,
            })
        })
        .collect();
    out.sort_by_key(|g| std::cmp::Reverse(g.bytes - g.previous_bytes));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(days: i64, per_day: f64) -> Vec<UsedPoint> {
        (0..=days * 2)
            .map(|i| UsedPoint {
                at_ms: i * 43_200_000,
                used_bytes: 100.0e9 + per_day * (i as f64 / 2.0),
            })
            .collect()
    }

    #[test]
    fn steady_growth_gives_days_until_full() {
        let pts = series(10, 2.0e9);
        let g = growth_per_day(&pts).unwrap();
        assert!((g - 2.0e9).abs() < 1.0e6);
        // usado 120 GB de 200 GB, +2 GB/dia => 40 dias
        let d = days_until_full(&pts, 200.0e9).unwrap();
        assert!((d - 40.0).abs() < 0.1, "{d}");
    }

    #[test]
    fn no_trend_without_enough_data_or_growth() {
        assert_eq!(growth_per_day(&series(2, 1.0e9)), None);
        assert_eq!(growth_per_day(&series(10, 1.0e9)[..4]), None);
        assert_eq!(days_until_full(&series(10, 0.0), 200.0e9), None);
        assert_eq!(days_until_full(&series(10, -1.0e9), 200.0e9), None);
    }

    #[test]
    fn folder_growth_compares_only_what_exists_in_both_and_sorts() {
        let prev = vec![
            ("C:\\a".to_owned(), 100),
            ("C:\\b".to_owned(), 500),
            ("C:\\c".to_owned(), 10),
        ];
        let cur = vec![
            ("c:\\A".to_owned(), 150),
            ("C:\\b".to_owned(), 900),
            ("C:\\novo".to_owned(), 5000),
            ("C:\\c".to_owned(), 11),
        ];
        let g = folder_growth(&prev, &cur, 20);
        let paths: Vec<&str> = g.iter().map(|x| x.path.as_str()).collect();
        assert_eq!(paths, vec!["C:\\b", "c:\\A"]);
    }
}

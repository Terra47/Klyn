//! Tabela SMART de discos ATA (a "VendorSpecific" de 512 bytes que o Windows entrega) e o
//! veredito Bom / Atenção / Ruim, no estilo do CrystalDiskInfo. Tudo puro e testado.
//!
//! Formato (padrão ATA, igual em todos os fabricantes): 2 bytes de revisão e 30 registros de 12
//! bytes: id (1), flags (2), valor atual (1), pior valor (1), bruto (6, little-endian), reservado (1).
//! O limite de cada atributo vem de outro bloco de 512 bytes: 2 bytes de revisão e 30 registros de
//! 12 bytes em que o byte 0 é o id e o byte 1 é o limite.

/// Um atributo SMART lido do disco.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SmartAttr {
    pub id: u8,
    pub current: u8,
    pub worst: u8,
    /// Limite do fabricante; 0 = sem limite informado.
    pub threshold: u8,
    /// Valor bruto de 48 bits.
    pub raw: u64,
}

impl SmartAttr {
    /// O valor normalizado caiu até o limite do fabricante: o próprio disco diz que está no fim.
    pub fn failing(&self) -> bool {
        self.threshold > 0 && self.current <= self.threshold
    }
}

/// Atributos de um bloco de 512 bytes; `thresholds` é opcional (o bloco de limites).
pub fn parse_smart(data: &[u8], thresholds: Option<&[u8]>) -> Vec<SmartAttr> {
    let mut out = Vec::new();
    for i in 0..30 {
        let base = 2 + i * 12;
        let Some(rec) = data.get(base..base + 12) else {
            break;
        };
        let id = rec[0];
        if id == 0 {
            continue;
        }
        let mut raw = 0u64;
        for (k, b) in rec[5..11].iter().enumerate() {
            raw |= u64::from(*b) << (8 * k);
        }
        let threshold = thresholds
            .and_then(|t| {
                (0..30).find_map(|j| {
                    let r = t.get(2 + j * 12..2 + j * 12 + 12)?;
                    (r[0] == id).then_some(r[1])
                })
            })
            .unwrap_or(0);
        out.push(SmartAttr {
            id,
            current: rec[3],
            worst: rec[4],
            threshold,
            raw,
        });
    }
    out
}

/// Atributos que o CrystalDiskInfo também destaca.
pub const ID_REALLOCATED: u8 = 5;
pub const ID_POWER_ON_HOURS: u8 = 9;
pub const ID_PENDING: u8 = 197;
pub const ID_UNCORRECTABLE: u8 = 198;
pub const ID_TEMPERATURE: u8 = 194;

pub fn raw_of(attrs: &[SmartAttr], id: u8) -> Option<u64> {
    attrs.iter().find(|a| a.id == id).map(|a| a.raw)
}

/// Veredito geral do disco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Sem nada preocupante nos dados que o sistema informou.
    Good,
    /// Algum sinal de atenção: vale fazer backup e acompanhar.
    Caution,
    /// O próprio disco ou o Windows indicam falha: salve seus dados agora.
    Bad,
    /// O sistema não informou dados suficientes para opinar.
    Unknown,
}

/// Por que o veredito não é "Bom" (códigos estáveis, traduzidos pela interface).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    WindowsUnhealthy,
    WindowsWarning,
    PredictFailure,
    AttributeFailing,
    WearCritical,
    WearHigh,
    Reallocated,
    Pending,
    Uncorrectable,
    IoErrors,
    TemperatureHigh,
}

impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Reason::WindowsUnhealthy => "windowsUnhealthy",
            Reason::WindowsWarning => "windowsWarning",
            Reason::PredictFailure => "predictFailure",
            Reason::AttributeFailing => "attributeFailing",
            Reason::WearCritical => "wearCritical",
            Reason::WearHigh => "wearHigh",
            Reason::Reallocated => "reallocated",
            Reason::Pending => "pending",
            Reason::Uncorrectable => "uncorrectable",
            Reason::IoErrors => "ioErrors",
            Reason::TemperatureHigh => "temperatureHigh",
        }
    }
}

/// Tudo o que se sabe do disco, com `None` onde o sistema não informou.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// 0 = saudável, 1 = aviso, 2 = não saudável (como o Windows classifica); `None` = sem dado.
    pub windows_status: Option<u8>,
    pub predict_failure: Option<bool>,
    pub is_hdd: bool,
    pub wear_percent: Option<u32>,
    pub temperature_c: Option<u32>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
    pub attrs: Vec<SmartAttr>,
}

/// Desgaste a partir do qual o disco é considerado quase no fim.
pub const WEAR_CRITICAL: u32 = 95;
pub const WEAR_HIGH: u32 = 80;

pub fn verdict(f: &Facts) -> (Verdict, Vec<Reason>) {
    let mut bad = Vec::new();
    let mut caution = Vec::new();
    match f.windows_status {
        Some(2) => bad.push(Reason::WindowsUnhealthy),
        Some(1) => caution.push(Reason::WindowsWarning),
        _ => {}
    }
    if f.predict_failure == Some(true) {
        bad.push(Reason::PredictFailure);
    }
    if f.attrs.iter().any(SmartAttr::failing) {
        bad.push(Reason::AttributeFailing);
    }
    if let Some(w) = f.wear_percent {
        if w >= WEAR_CRITICAL {
            bad.push(Reason::WearCritical);
        } else if w >= WEAR_HIGH {
            caution.push(Reason::WearHigh);
        }
    }
    if raw_of(&f.attrs, ID_REALLOCATED).unwrap_or(0) > 0 {
        caution.push(Reason::Reallocated);
    }
    if raw_of(&f.attrs, ID_PENDING).unwrap_or(0) > 0 {
        caution.push(Reason::Pending);
    }
    if raw_of(&f.attrs, ID_UNCORRECTABLE).unwrap_or(0) > 0 {
        caution.push(Reason::Uncorrectable);
    }
    if f.read_errors.unwrap_or(0) > 0 || f.write_errors.unwrap_or(0) > 0 {
        caution.push(Reason::IoErrors);
    }
    let limit = if f.is_hdd { 55 } else { 70 };
    if f.temperature_c.is_some_and(|t| t >= limit) {
        caution.push(Reason::TemperatureHigh);
    }
    let any_data = f.windows_status.is_some()
        || f.predict_failure.is_some()
        || f.wear_percent.is_some()
        || f.temperature_c.is_some()
        || !f.attrs.is_empty();
    if !bad.is_empty() {
        bad.extend(caution);
        (Verdict::Bad, bad)
    } else if !caution.is_empty() {
        (Verdict::Caution, caution)
    } else if any_data {
        (Verdict::Good, Vec::new())
    } else {
        (Verdict::Unknown, Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(attrs: &[(u8, u8, u8, u64)]) -> Vec<u8> {
        let mut b = vec![0u8; 512];
        for (i, (id, cur, worst, raw)) in attrs.iter().enumerate() {
            let base = 2 + i * 12;
            b[base] = *id;
            b[base + 3] = *cur;
            b[base + 4] = *worst;
            b[base + 5..base + 11].copy_from_slice(&raw.to_le_bytes()[..6]);
        }
        b
    }

    fn thresholds(t: &[(u8, u8)]) -> Vec<u8> {
        let mut b = vec![0u8; 512];
        for (i, (id, th)) in t.iter().enumerate() {
            b[2 + i * 12] = *id;
            b[2 + i * 12 + 1] = *th;
        }
        b
    }

    #[test]
    fn parses_attributes_with_48_bit_raw_and_thresholds() {
        let d = block(&[(5, 100, 100, 12), (9, 97, 97, 0x0001_0203_0405)]);
        let t = thresholds(&[(5, 36), (9, 0)]);
        let a = parse_smart(&d, Some(&t));
        assert_eq!(a.len(), 2);
        assert_eq!((a[0].id, a[0].raw, a[0].threshold), (5, 12, 36));
        assert_eq!(a[1].raw, 0x0001_0203_0405);
        assert!(!a[0].failing());
    }

    #[test]
    fn short_or_empty_blocks_never_panic() {
        assert!(parse_smart(&[], None).is_empty());
        assert!(parse_smart(&[1u8; 40], None).len() <= 30);
    }

    #[test]
    fn failing_when_value_reaches_manufacturer_threshold() {
        let d = block(&[(5, 30, 30, 0)]);
        let t = thresholds(&[(5, 36)]);
        let a = parse_smart(&d, Some(&t));
        assert!(a[0].failing());
        let (v, why) = verdict(&Facts {
            attrs: a,
            ..Facts::default()
        });
        assert_eq!(v, Verdict::Bad);
        assert!(why.contains(&Reason::AttributeFailing));
    }

    #[test]
    fn caution_for_reallocated_pending_and_errors_but_good_when_clean() {
        let clean = Facts {
            windows_status: Some(0),
            wear_percent: Some(3),
            temperature_c: Some(35),
            ..Facts::default()
        };
        assert_eq!(verdict(&clean).0, Verdict::Good);
        let realloc = Facts {
            attrs: parse_smart(&block(&[(5, 100, 100, 2), (197, 100, 100, 1)]), None),
            ..clean.clone()
        };
        let (v, why) = verdict(&realloc);
        assert_eq!(v, Verdict::Caution);
        assert!(why.contains(&Reason::Reallocated) && why.contains(&Reason::Pending));
    }

    #[test]
    fn windows_and_predict_failure_make_it_bad_and_wear_thresholds_apply() {
        let f = Facts {
            windows_status: Some(2),
            ..Facts::default()
        };
        assert_eq!(verdict(&f).0, Verdict::Bad);
        let p = Facts {
            predict_failure: Some(true),
            ..Facts::default()
        };
        assert_eq!(verdict(&p).0, Verdict::Bad);
        let w = |x| Facts {
            wear_percent: Some(x),
            ..Facts::default()
        };
        assert_eq!(verdict(&w(79)).0, Verdict::Good);
        assert_eq!(verdict(&w(80)).0, Verdict::Caution);
        assert_eq!(verdict(&w(95)).0, Verdict::Bad);
    }

    #[test]
    fn hdd_is_warned_earlier_on_temperature_and_missing_data_is_unknown() {
        let hdd = Facts {
            is_hdd: true,
            temperature_c: Some(55),
            ..Facts::default()
        };
        assert_eq!(verdict(&hdd).0, Verdict::Caution);
        let ssd = Facts {
            temperature_c: Some(55),
            ..Facts::default()
        };
        assert_eq!(verdict(&ssd).0, Verdict::Good);
        assert_eq!(verdict(&Facts::default()).0, Verdict::Unknown);
    }
}

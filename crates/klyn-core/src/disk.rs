//! Avaliação simples da saúde de um disco a partir do que o Windows informa. Nada aqui é
//! estimado: cada aviso vem de um valor lido do sistema, e valor ausente não gera aviso.

/// Situação geral informada pelo Windows para o disco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Healthy,
    Warning,
    Unhealthy,
    Unknown,
}

/// Motivo de atenção (código estável, traduzido pela interface).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// O Windows marcou o disco como "aviso".
    WindowsWarning,
    /// O Windows marcou o disco como "não saudável".
    WindowsUnhealthy,
    /// Desgaste acumulado alto (SSD).
    HighWear,
    /// O disco registrou erros de leitura ou escrita.
    IoErrors,
    /// Temperatura alta.
    HighTemperature,
}

/// Valores lidos do sistema; `None` = o sistema não informou.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reading {
    pub wear_percent: Option<u32>,
    pub temperature_c: Option<u32>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
}

/// Desgaste (0 a 100, 100 = fim da vida) a partir do qual vale avisar.
pub const WEAR_WARN_PERCENT: u32 = 80;
/// Temperatura em °C a partir da qual vale avisar.
pub const TEMP_WARN_C: u32 = 70;

pub fn assess(health: Health, r: &Reading) -> Vec<Note> {
    let mut out = Vec::new();
    match health {
        Health::Warning => out.push(Note::WindowsWarning),
        Health::Unhealthy => out.push(Note::WindowsUnhealthy),
        Health::Healthy | Health::Unknown => {}
    }
    if r.wear_percent.is_some_and(|w| w >= WEAR_WARN_PERCENT) {
        out.push(Note::HighWear);
    }
    if r.read_errors.unwrap_or(0) > 0 || r.write_errors.unwrap_or(0) > 0 {
        out.push(Note::IoErrors);
    }
    if r.temperature_c.is_some_and(|t| t >= TEMP_WARN_C) {
        out.push(Note::HighTemperature);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_disk_without_data_has_no_notes() {
        assert!(assess(Health::Healthy, &Reading::default()).is_empty());
        assert!(assess(Health::Unknown, &Reading::default()).is_empty());
    }

    #[test]
    fn windows_status_is_reported_as_is() {
        assert_eq!(
            assess(Health::Warning, &Reading::default()),
            vec![Note::WindowsWarning]
        );
        assert_eq!(
            assess(Health::Unhealthy, &Reading::default()),
            vec![Note::WindowsUnhealthy]
        );
    }

    #[test]
    fn thresholds_are_inclusive_and_missing_values_never_warn() {
        let r = Reading {
            wear_percent: Some(80),
            temperature_c: Some(70),
            read_errors: Some(0),
            write_errors: Some(3),
        };
        assert_eq!(
            assess(Health::Healthy, &r),
            vec![Note::HighWear, Note::IoErrors, Note::HighTemperature]
        );
        let ok = Reading {
            wear_percent: Some(79),
            temperature_c: Some(69),
            read_errors: Some(0),
            write_errors: None,
        };
        assert!(assess(Health::Healthy, &ok).is_empty());
    }
}

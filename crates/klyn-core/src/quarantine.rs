//! Prazo da quarentena: quanto tempo um item removido fica restaurável antes de ser apagado.
//! O usuário escolhe entre três prazos; o padrão é 7 dias.

/// Prazos permitidos. Qualquer outro valor lido do armazenamento volta ao padrão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuarantineRetention {
    #[default]
    Days7,
    Days30,
    /// Três meses, contados como 90 dias.
    Months3,
}

impl QuarantineRetention {
    pub const ALL: [Self; 3] = [Self::Days7, Self::Days30, Self::Months3];

    pub fn days(self) -> u32 {
        match self {
            Self::Days7 => 7,
            Self::Days30 => 30,
            Self::Months3 => 90,
        }
    }

    /// Código estável gravado nas configurações.
    pub fn code(self) -> &'static str {
        match self {
            Self::Days7 => "7d",
            Self::Days30 => "30d",
            Self::Months3 => "3m",
        }
    }

    /// Lê o código; valor ausente ou desconhecido resulta no padrão (7 dias).
    pub fn from_code(code: Option<&str>) -> Self {
        Self::ALL
            .into_iter()
            .find(|r| Some(r.code()) == code)
            .unwrap_or_default()
    }

    pub fn millis(self) -> u64 {
        u64::from(self.days()) * 24 * 60 * 60 * 1000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_seven_days() {
        assert_eq!(QuarantineRetention::default().days(), 7);
        assert_eq!(QuarantineRetention::from_code(None).days(), 7);
    }

    #[test]
    fn codes_round_trip_and_unknown_falls_back() {
        for r in QuarantineRetention::ALL {
            assert_eq!(QuarantineRetention::from_code(Some(r.code())), r);
        }
        assert_eq!(QuarantineRetention::from_code(Some("1d")).days(), 7);
        assert_eq!(QuarantineRetention::Months3.days(), 90);
        assert_eq!(QuarantineRetention::Days30.millis(), 30 * 86_400_000);
    }
}

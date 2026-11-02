//! Histórico de métricas: buffer circular em memória (amostras de 1 s) e agregação por minuto
//! (média, máximo e p95). Lógica pura; quem amostra e quem grava no banco ficam fora do núcleo.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Buffer circular de tamanho fixo: ao encher, descarta a amostra mais antiga.
#[derive(Debug, Clone)]
pub struct RingBuffer<T> {
    items: VecDeque<T>,
    capacity: usize,
}

impl<T> RingBuffer<T> {
    /// `capacity` mínima é 1.
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            items: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    pub fn push(&mut self, item: T) {
        if self.items.len() == self.capacity {
            self.items.pop_front();
        }
        self.items.push_back(item);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Da mais antiga para a mais recente.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }
}

/// Resumo de um minuto de amostras de 1 s.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MinuteStat {
    /// Início do minuto, em ms desde a época Unix (sempre múltiplo de 60 000).
    pub minute_start_ms: i64,
    pub avg: f64,
    pub max: f64,
    pub p95: f64,
    pub samples: u32,
}

const MINUTE_MS: i64 = 60_000;

/// Acumula amostras e emite um `MinuteStat` quando o minuto vira.
#[derive(Debug, Default)]
pub struct MinuteAggregator {
    current_minute: Option<i64>,
    values: Vec<f64>,
}

fn summarize(minute_start_ms: i64, values: &mut [f64]) -> Option<MinuteStat> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    let sum: f64 = values.iter().sum();
    // p95 por posto mais próximo: menor valor que cobre 95% das amostras.
    let rank = ((n as f64) * 0.95).ceil() as usize;
    Some(MinuteStat {
        minute_start_ms,
        avg: sum / n as f64,
        max: values[n - 1],
        p95: values[rank.clamp(1, n) - 1],
        samples: u32::try_from(n).unwrap_or(u32::MAX),
    })
}

impl MinuteAggregator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra uma amostra. Valores não finitos são ignorados (nada de métrica inventada).
    /// Se a amostra pertence a um minuto posterior ao atual, devolve o resumo do minuto anterior.
    pub fn push(&mut self, timestamp_ms: i64, value: f64) -> Option<MinuteStat> {
        if !value.is_finite() {
            return None;
        }
        let minute = timestamp_ms.div_euclid(MINUTE_MS) * MINUTE_MS;
        match self.current_minute {
            Some(current) if minute < current => None, // amostra atrasada: descartada
            Some(current) if minute > current => {
                let done = summarize(current, &mut self.values);
                self.values.clear();
                self.values.push(value);
                self.current_minute = Some(minute);
                done
            }
            _ => {
                self.current_minute = Some(minute);
                self.values.push(value);
                None
            }
        }
    }

    /// Fecha o minuto em andamento (ex.: ao encerrar o app).
    pub fn flush(&mut self) -> Option<MinuteStat> {
        let minute = self.current_minute.take()?;
        let done = summarize(minute, &mut self.values);
        self.values.clear();
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_drops_oldest() {
        let mut b = RingBuffer::new(3);
        for i in 1..=5 {
            b.push(i);
        }
        assert_eq!(b.iter().copied().collect::<Vec<_>>(), vec![3, 4, 5]);
        assert_eq!(b.len(), 3);
    }

    #[test]
    fn ring_buffer_capacity_is_at_least_one() {
        let mut b = RingBuffer::new(0);
        b.push(1);
        b.push(2);
        assert_eq!(b.iter().copied().collect::<Vec<_>>(), vec![2]);
    }

    #[test]
    fn minute_is_emitted_when_the_next_one_starts() {
        let mut a = MinuteAggregator::new();
        for s in 0..60 {
            assert!(a.push(s * 1000, (s + 1) as f64).is_none());
        }
        let stat = a.push(60_000, 5.0).expect("minuto completo");
        assert_eq!(stat.minute_start_ms, 0);
        assert_eq!(stat.samples, 60);
        assert_eq!(stat.max, 60.0);
        assert!((stat.avg - 30.5).abs() < 1e-9);
        // p95 de 1..=60 por posto mais próximo: ceil(57) = 57º valor.
        assert_eq!(stat.p95, 57.0);
    }

    #[test]
    fn non_finite_and_late_samples_are_ignored() {
        let mut a = MinuteAggregator::new();
        a.push(120_000, 1.0);
        assert!(a.push(120_500, f64::NAN).is_none());
        assert!(a.push(10_000, 99.0).is_none());
        let stat = a.flush().expect("há amostras");
        assert_eq!(stat.samples, 1);
        assert_eq!(stat.max, 1.0);
    }

    #[test]
    fn flush_on_empty_is_none() {
        assert!(MinuteAggregator::new().flush().is_none());
    }

    #[test]
    fn negative_timestamps_bucket_consistently() {
        let mut a = MinuteAggregator::new();
        a.push(-1, 1.0);
        let stat = a.push(0, 2.0).expect("minuto anterior");
        assert_eq!(stat.minute_start_ms, -60_000);
    }
}

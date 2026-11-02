//! Uso de CPU por processo, calculado a partir do tempo de CPU acumulado.
//!
//! O sistema só informa quanto tempo de CPU um processo já consumiu. O percentual vem da
//! diferença entre duas leituras dividida pelo tempo real decorrido e pelo número de núcleos
//! lógicos (100 % = todos os núcleos ocupados). A primeira leitura de um processo não tem
//! percentual: o Klyn mostra "sem dado" em vez de inventar um número.

use std::collections::HashMap;

/// Unidade do tempo de CPU acumulado: 100 ns, como no Windows.
const UNITS_PER_MS: f64 = 10_000.0;

#[derive(Debug, Default)]
pub struct ProcessCpuTracker {
    last: HashMap<u32, (u64, u64)>, // pid -> (instante em ms, tempo de CPU acumulado)
}

impl ProcessCpuTracker {
    /// Registra a leitura de um processo e devolve o percentual desde a leitura anterior.
    /// `None` na primeira leitura, com relógio parado/retrocedido ou contador que diminuiu
    /// (PID reaproveitado por outro processo).
    pub fn observe(
        &mut self,
        pid: u32,
        now_ms: u64,
        cpu_time_100ns: u64,
        logical_cores: u32,
    ) -> Option<f64> {
        let prev = self.last.insert(pid, (now_ms, cpu_time_100ns));
        let (t0, c0) = prev?;
        if now_ms <= t0 || cpu_time_100ns < c0 || logical_cores == 0 {
            return None;
        }
        let used_ms = (cpu_time_100ns - c0) as f64 / UNITS_PER_MS;
        let wall_ms = (now_ms - t0) as f64;
        let pct = used_ms / (wall_ms * f64::from(logical_cores)) * 100.0;
        Some(pct.clamp(0.0, 100.0))
    }

    /// Esquece processos que não existem mais, para a tabela não crescer.
    pub fn retain_alive(&mut self, alive: &[u32]) {
        self.last.retain(|pid, _| alive.contains(pid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_reading_has_no_percentage() {
        let mut t = ProcessCpuTracker::default();
        assert_eq!(t.observe(1, 1000, 0, 4), None);
    }

    #[test]
    fn half_of_one_core_on_four_cores() {
        let mut t = ProcessCpuTracker::default();
        t.observe(1, 0, 0, 4);
        // 1000 ms de relógio, 500 ms de CPU => 0,5 núcleo de 4 = 12,5 %.
        let p = t.observe(1, 1000, 500 * 10_000, 4).unwrap();
        assert!((p - 12.5).abs() < 1e-9);
    }

    #[test]
    fn counter_going_back_means_reused_pid() {
        let mut t = ProcessCpuTracker::default();
        t.observe(1, 0, 9_000_000, 4);
        assert_eq!(t.observe(1, 1000, 100, 4), None);
        // a leitura seguinte já volta a ter base
        assert!(t.observe(1, 2000, 100, 4).is_some());
    }

    #[test]
    fn stopped_clock_and_zero_cores_give_none() {
        let mut t = ProcessCpuTracker::default();
        t.observe(1, 500, 0, 4);
        assert_eq!(t.observe(1, 500, 10, 4), None);
        assert_eq!(t.observe(1, 900, 20, 0), None);
    }

    #[test]
    fn dead_processes_are_forgotten() {
        let mut t = ProcessCpuTracker::default();
        t.observe(1, 0, 0, 4);
        t.observe(2, 0, 0, 4);
        t.retain_alive(&[2]);
        assert_eq!(t.observe(1, 1000, 10, 4), None);
        assert!(t.observe(2, 1000, 10, 4).is_some());
    }

    #[test]
    fn result_is_clamped_to_100() {
        let mut t = ProcessCpuTracker::default();
        t.observe(1, 0, 0, 1);
        let p = t.observe(1, 100, 10 * 100 * 10_000, 1).unwrap();
        assert_eq!(p, 100.0);
    }
}

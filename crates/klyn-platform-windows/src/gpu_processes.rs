//! GPU e memória de vídeo por processo, pelos contadores "GPU Engine" e "GPU Process Memory" do
//! PDH (os mesmos do Gerenciador de Tarefas). Só leitura. A porcentagem precisa de duas coletas;
//! por isso a leitura espera um intervalo curto entre elas e já devolve o valor medido.

use crate::convert::{gpu_memory_by_pid, gpu_utilization_by_pid};
use crate::gpu::{add_counter, open_query, read_array, ERROR_SUCCESS, SAMPLE_GAP};
use windows::core::w;
use windows::Win32::System::Performance::PdhCollectQueryData;

#[derive(Debug, Clone, PartialEq)]
pub struct GpuProc {
    pub pid: u32,
    /// Motor mais ocupado do processo, 0 a 100. `None` se o contador não existe.
    pub utilization_percent: Option<f64>,
    /// Memória de vídeo dedicada em uso. `None` se o contador não existe.
    pub vram_bytes: Option<u64>,
}

/// Processos que usam a GPU agora. Erro quando nem o contador de motor existe (sem driver WDDM 2.0+).
pub fn read() -> Result<Vec<GpuProc>, String> {
    let query = open_query()?;
    let engine = add_counter(&query, w!("\\GPU Engine(*)\\Utilization Percentage"))
        .map_err(|e| format!("contador de GPU indisponível: {e}"))?;
    let memory = add_counter(&query, w!("\\GPU Process Memory(*)\\Dedicated Usage")).ok();

    // SAFETY: `query` é um handle válido durante todo o escopo.
    let first = unsafe { PdhCollectQueryData(query.0) };
    if first != ERROR_SUCCESS {
        return Err(format!("coleta falhou (0x{first:08X})"));
    }
    std::thread::sleep(SAMPLE_GAP);
    // SAFETY: idem.
    let second = unsafe { PdhCollectQueryData(query.0) };
    if second != ERROR_SUCCESS {
        return Err(format!("coleta falhou (0x{second:08X})"));
    }

    let util = gpu_utilization_by_pid(&read_array(engine)?);
    let mem = memory
        .and_then(|c| read_array(c).ok())
        .map(|s| gpu_memory_by_pid(&s));

    let mut pids: Vec<u32> = util.iter().map(|(p, _)| *p).collect();
    if let Some(m) = &mem {
        pids.extend(m.iter().map(|(p, _)| *p));
    }
    pids.sort_unstable();
    pids.dedup();
    Ok(pids
        .into_iter()
        .map(|pid| GpuProc {
            pid,
            utilization_percent: Some(
                util.iter()
                    .find(|(p, _)| *p == pid)
                    .map_or(0.0, |(_, v)| *v),
            ),
            vram_bytes: mem
                .as_ref()
                .map(|m| m.iter().find(|(p, _)| *p == pid).map_or(0, |(_, v)| *v)),
        })
        .collect())
}

//! Memória em detalhe: `GetPerformanceInfo` (commit, limite, cache, kernel) e contadores do PDH
//! (standby, modificada, livre, comprimida e leituras da paginação por segundo).
//! Cada leitura abre uma consulta nova e coleta duas vezes, com um intervalo curto, porque a taxa
//! de paginação só existe entre duas coletas.

use klyn_platform::model::{Access, MemoryDetail};
use klyn_platform::{MemoryDetailSource, PlatformError, ProcessSource};
use std::time::Duration;
use std::time::Instant;
use windows::core::{w, PCWSTR};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};

const ERROR_SUCCESS: u32 = 0;
const PDH_CSTATUS_VALID_DATA: u32 = 0;
const PDH_CSTATUS_NEW_DATA: u32 = 1;
const SAMPLE_GAP: Duration = Duration::from_millis(300);

#[derive(Debug, Default)]
pub struct WindowsMemoryDetail;

struct Query(PDH_HQUERY);
impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: a consulta foi aberta em `open_query` e só é fechada aqui.
        unsafe { PdhCloseQuery(self.0) };
    }
}

fn open_query() -> Result<Query, String> {
    let mut q = PDH_HQUERY::default();
    // SAFETY: `q` é um ponteiro de saída válido.
    let status = unsafe { PdhOpenQueryW(None, 0, &mut q) };
    if status != ERROR_SUCCESS {
        return Err(format!("PdhOpenQueryW falhou (0x{status:08X})"));
    }
    Ok(Query(q))
}

fn add_counter(q: &Query, path: PCWSTR) -> Result<PDH_HCOUNTER, String> {
    let mut c = PDH_HCOUNTER::default();
    // SAFETY: `path` é uma string terminada em zero estática; `c` é saída válida.
    let status = unsafe { PdhAddEnglishCounterW(q.0, path, 0, &mut c) };
    if status != ERROR_SUCCESS {
        return Err(format!("contador indisponível (0x{status:08X})"));
    }
    Ok(c)
}

fn read(counter: &Result<PDH_HCOUNTER, String>) -> Access<f64> {
    let c = match counter {
        Ok(c) => *c,
        Err(reason) => {
            return Access::Unavailable {
                reason: reason.clone(),
            }
        }
    };
    let mut value = PDH_FMT_COUNTERVALUE::default();
    // SAFETY: `c` pertence a uma consulta ainda aberta; `value` é saída válida.
    let status = unsafe { PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, None, &mut value) };
    if status != ERROR_SUCCESS {
        return Access::Unavailable {
            reason: format!("PdhGetFormattedCounterValue falhou (0x{status:08X})"),
        };
    }
    if value.CStatus == PDH_CSTATUS_VALID_DATA || value.CStatus == PDH_CSTATUS_NEW_DATA {
        // SAFETY: com `PDH_FMT_DOUBLE` e status válido, o campo ativo da união é `doubleValue`.
        let v = unsafe { value.Anonymous.doubleValue };
        if v.is_finite() {
            return Access::Available(v);
        }
    }
    Access::Unavailable {
        reason: "o contador não trouxe valor válido".into(),
    }
}

fn bytes(a: Access<f64>) -> Access<u64> {
    match a {
        Access::Available(v) => Access::Available(v.max(0.0) as u64),
        Access::Denied => Access::Denied,
        Access::Unavailable { reason } => Access::Unavailable { reason },
    }
}

fn sum(parts: [Access<u64>; 3]) -> Access<u64> {
    let mut total = 0u64;
    for p in parts {
        match p {
            Access::Available(v) => total = total.saturating_add(v),
            other => return other,
        }
    }
    Access::Available(total)
}

impl MemoryDetailSource for WindowsMemoryDetail {
    fn memory_detail(&self) -> klyn_platform::Result<MemoryDetail> {
        let mut info = PERFORMANCE_INFORMATION {
            cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32,
            ..Default::default()
        };
        // SAFETY: `info` é válido e `cb` informa o tamanho da estrutura.
        unsafe { GetPerformanceInfo(&mut info, info.cb) }
            .map_err(|e| PlatformError::Os(format!("GetPerformanceInfo falhou: {e}")))?;
        let page = info.PageSize as u64;
        let pages = |n: usize| (n as u64).saturating_mul(page);

        let reads_before = crate::ntmem::page_reads_total();
        let started = Instant::now();
        let counters = open_query().map(|q| {
            let standby = [
                add_counter(&q, w!("\\Memory\\Standby Cache Reserve Bytes")),
                add_counter(&q, w!("\\Memory\\Standby Cache Normal Priority Bytes")),
                add_counter(&q, w!("\\Memory\\Standby Cache Core Bytes")),
            ];
            let modified = add_counter(&q, w!("\\Memory\\Modified Page List Bytes"));
            let free = add_counter(&q, w!("\\Memory\\Free & Zero Page List Bytes"));
            let paging = add_counter(&q, w!("\\Memory\\Pages Input/sec"));
            let compressed = add_counter(&q, w!("\\Process(Memory Compression)\\Working Set"));
            // SAFETY: a consulta é válida; duas coletas com intervalo dão a taxa de paginação.
            unsafe { PdhCollectQueryData(q.0) };
            std::thread::sleep(SAMPLE_GAP);
            // SAFETY: idem.
            unsafe { PdhCollectQueryData(q.0) };
            let standby_bytes = sum([
                bytes(read(&standby[0])),
                bytes(read(&standby[1])),
                bytes(read(&standby[2])),
            ]);
            (
                standby_bytes,
                bytes(read(&modified)),
                bytes(read(&free)),
                bytes(read(&compressed)),
                read(&paging),
            )
        });

        let unavailable = |reason: &str| Access::Unavailable {
            reason: reason.to_owned(),
        };
        let (standby, modified, free, compressed, paging) = match counters {
            Ok(t) => t,
            Err(reason) => (
                unavailable(&reason),
                unavailable(&reason),
                unavailable(&reason),
                unavailable(&reason),
                Access::Unavailable { reason },
            ),
        };

        // Alternativas quando os contadores do PDH não existem ou não respondem
        // (ex.: 0xC0000BB8 com contadores desativados). Cada uma vem do kernel ou da lista de
        // processos e o motivo das duas falhas fica junto, nunca escondido.
        let both = |pdh: &Access<u64>, other: String| match pdh {
            Access::Unavailable { reason } => format!("PDH: {reason}; alternativa: {other}"),
            _ => other,
        };
        let lists = if [&standby, &modified, &free]
            .iter()
            .any(|a| !matches!(a, Access::Available(_)))
        {
            Some(crate::ntmem::memory_lists())
        } else {
            None
        };
        let from_lists = |pdh: Access<u64>, pick: fn(&crate::ntmem::MemoryLists) -> u64| {
            if matches!(pdh, Access::Available(_)) {
                return pdh;
            }
            match &lists {
                Some(Ok(l)) => Access::Available(pick(l).saturating_mul(page)),
                Some(Err(e)) => Access::Unavailable {
                    reason: both(&pdh, e.clone()),
                },
                None => pdh,
            }
        };
        let standby = from_lists(standby, |l| l.standby_pages);
        let modified = from_lists(modified, |l| l.modified_pages);
        let free = from_lists(free, |l| l.free_and_zero_pages);

        let compressed = if matches!(compressed, Access::Available(_)) {
            compressed
        } else {
            match compressed_from_processes() {
                Ok(v) => Access::Available(v),
                Err(e) => Access::Unavailable {
                    reason: both(&compressed, e),
                },
            }
        };

        let paging = if matches!(paging, Access::Available(_)) {
            paging
        } else {
            let secs = started.elapsed().as_secs_f64();
            match (reads_before, crate::ntmem::page_reads_total()) {
                (Ok(a), Ok(b)) if secs > 0.0 && b >= a => Access::Available((b - a) as f64 / secs),
                (Err(e), _) | (_, Err(e)) => Access::Unavailable {
                    reason: match &paging {
                        Access::Unavailable { reason } => {
                            format!("PDH: {reason}; alternativa: {e}")
                        }
                        _ => e,
                    },
                },
                _ => Access::Unavailable {
                    reason: "leituras de paginação sem variação válida".into(),
                },
            }
        };

        Ok(MemoryDetail {
            physical_total_bytes: pages(info.PhysicalTotal),
            available_bytes: pages(info.PhysicalAvailable),
            commit_total_bytes: pages(info.CommitTotal),
            commit_limit_bytes: pages(info.CommitLimit),
            commit_peak_bytes: Some(pages(info.CommitPeak)),
            system_cache_bytes: pages(info.SystemCache),
            kernel_paged_bytes: pages(info.KernelPaged),
            kernel_nonpaged_bytes: pages(info.KernelNonpaged),
            standby_bytes: standby,
            modified_bytes: modified,
            free_bytes: free,
            compressed_bytes: compressed,
            pages_input_per_sec: paging,
            source: "GetPerformanceInfo + PDH \\Memory (alternativa: NtQuerySystemInformation, em modo usuário)".into(),
        })
    }
}

/// Tamanho do armazenamento comprimido = conjunto de trabalho do processo "Memory Compression".
fn compressed_from_processes() -> Result<u64, String> {
    let procs = crate::processes::WindowsProcesses
        .processes()
        .map_err(|e| e.to_string())?;
    // A lista foi lida com sucesso e não tem o processo: a compressão de memória não está
    // ativa neste Windows (ex.: Windows Server), então não há nada comprimido.
    let Some(p) = procs
        .iter()
        .find(|p| p.image_name.eq_ignore_ascii_case("Memory Compression"))
    else {
        return Ok(0);
    };
    match &p.working_set_bytes {
        Access::Available(v) => Ok(*v),
        Access::Denied => Err("acesso negado ao processo Memory Compression".into()),
        Access::Unavailable { reason } => Err(reason.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::unwrap_used, clippy::expect_used)]
    fn compressed_size_comes_from_the_process_list() {
        // Em Windows sem compressão de memória (Server) o resultado é 0; com ela, é maior que 0.
        let v = compressed_from_processes().expect("lista de processos");
        eprintln!("memória comprimida (alternativa): {v} bytes");
    }
}

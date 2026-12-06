//! Memória em detalhe: `GetPerformanceInfo` (commit, limite, cache, kernel) e contadores do PDH
//! (standby, modificada, livre, comprimida e leituras da paginação por segundo).
//! Cada leitura abre uma consulta nova e coleta duas vezes, com um intervalo curto, porque a taxa
//! de paginação só existe entre duas coletas.

use klyn_platform::model::{Access, MemoryDetail};
use klyn_platform::{MemoryDetailSource, PlatformError};
use std::time::Duration;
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

        Ok(MemoryDetail {
            physical_total_bytes: pages(info.PhysicalTotal),
            available_bytes: pages(info.PhysicalAvailable),
            commit_total_bytes: pages(info.CommitTotal),
            commit_limit_bytes: pages(info.CommitLimit),
            commit_peak_bytes: pages(info.CommitPeak),
            system_cache_bytes: pages(info.SystemCache),
            kernel_paged_bytes: pages(info.KernelPaged),
            kernel_nonpaged_bytes: pages(info.KernelNonpaged),
            standby_bytes: standby,
            modified_bytes: modified,
            free_bytes: free,
            compressed_bytes: compressed,
            pages_input_per_sec: paging,
            source: "GetPerformanceInfo + PDH \\Memory".into(),
        })
    }
}

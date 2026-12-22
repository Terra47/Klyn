//! Uso de GPU pelos contadores "GPU Engine" e "GPU Adapter Memory" do PDH (os mesmos do
//! Gerenciador de Tarefas). Cada leitura abre uma consulta nova para enxergar processos novos
//! (contadores com curinga só expandem as instâncias existentes no momento em que são adicionados).

use crate::convert::gpu_utilization;
use klyn_platform::model::{Access, GpuUsage};
use klyn_platform::{GpuSource, PlatformError};
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

pub(crate) const ERROR_SUCCESS: u32 = 0;
/// Valor como double, sem limitar a 100 (PDH_FMT_NOCAP100 = 0x8000): somamos entre processos.
const FORMAT: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x0000_8000);
const PDH_MORE_DATA: u32 = 0x800007D2;
const SOURCE: &str = "PDH: \\GPU Engine(*)\\Utilization Percentage";
/// Intervalo entre as duas coletas que o PDH precisa para calcular uma taxa.
pub(crate) const SAMPLE_GAP: Duration = Duration::from_millis(300);

#[derive(Debug, Default)]
pub struct WindowsGpu;

pub(crate) struct Query(pub(crate) PDH_HQUERY);
impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: a consulta foi aberta por `open_query` e só é fechada aqui.
        unsafe { PdhCloseQuery(self.0) };
    }
}

pub(crate) fn open_query() -> Result<Query, String> {
    let mut q = PDH_HQUERY::default();
    // SAFETY: `q` é um ponteiro de saída válido.
    let status = unsafe { PdhOpenQueryW(None, 0, &mut q) };
    if status != ERROR_SUCCESS {
        return Err(format!("PdhOpenQueryW falhou (0x{status:08X})"));
    }
    Ok(Query(q))
}

pub(crate) fn add_counter(q: &Query, path: PCWSTR) -> Result<PDH_HCOUNTER, String> {
    let mut c = PDH_HCOUNTER::default();
    // SAFETY: `path` é uma string terminada em zero estática; `c` é saída válida.
    let status = unsafe { PdhAddEnglishCounterW(q.0, path, 0, &mut c) };
    if status != ERROR_SUCCESS {
        return Err(format!("PdhAddEnglishCounterW falhou (0x{status:08X})"));
    }
    Ok(c)
}

pub(crate) fn read_array(counter: PDH_HCOUNTER) -> Result<Vec<(String, f64)>, String> {
    let (mut size, mut count) = (0u32, 0u32);
    // SAFETY: primeira chamada só descobre o tamanho do buffer.
    let status =
        unsafe { PdhGetFormattedCounterArrayW(counter, FORMAT, &mut size, &mut count, None) };
    if status != PDH_MORE_DATA {
        return if status == ERROR_SUCCESS {
            Ok(Vec::new())
        } else {
            Err(format!(
                "PdhGetFormattedCounterArrayW falhou (0x{status:08X})"
            ))
        };
    }
    // u64 garante o alinhamento dos itens.
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    let items = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    // SAFETY: `buf` tem ao menos `size` bytes e alinhamento de 8.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(counter, FORMAT, &mut size, &mut count, Some(items))
    };
    if status != ERROR_SUCCESS {
        return Err(format!(
            "PdhGetFormattedCounterArrayW falhou (0x{status:08X})"
        ));
    }
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        // SAFETY: o PDH preencheu `count` itens; `szName` aponta para texto dentro do buffer.
        let item = unsafe { &*items.add(i) };
        let name = unsafe { item.szName.to_string() }.unwrap_or_default();
        // SAFETY: com PDH_FMT_DOUBLE o campo ativo da união é `doubleValue`.
        let value = unsafe { item.FmtValue.Anonymous.doubleValue };
        out.push((name, value));
    }
    Ok(out)
}

impl GpuSource for WindowsGpu {
    fn gpu_usage(&self) -> klyn_platform::Result<GpuUsage> {
        let unavailable = |reason: String| GpuUsage {
            utilization_percent: Access::Unavailable {
                reason: reason.clone(),
            },
            dedicated_memory_used_bytes: Access::Unavailable { reason },
            source: SOURCE.into(),
        };

        let query = open_query().map_err(PlatformError::Os)?;
        let engine = match add_counter(&query, w!("\\GPU Engine(*)\\Utilization Percentage")) {
            Ok(c) => c,
            // Sem GPU/driver WDDM 2.0+ o contador não existe: indisponível, com motivo.
            Err(e) => return Ok(unavailable(format!("contador de GPU indisponível: {e}"))),
        };
        let memory = add_counter(&query, w!("\\GPU Adapter Memory(*)\\Dedicated Usage")).ok();

        // SAFETY: `query` é um handle válido durante todo o escopo.
        let first = unsafe { PdhCollectQueryData(query.0) };
        if first != ERROR_SUCCESS {
            return Ok(unavailable(format!("coleta falhou (0x{first:08X})")));
        }
        std::thread::sleep(SAMPLE_GAP);
        // SAFETY: idem.
        let second = unsafe { PdhCollectQueryData(query.0) };
        if second != ERROR_SUCCESS {
            return Ok(unavailable(format!("coleta falhou (0x{second:08X})")));
        }

        let utilization = match read_array(engine) {
            Ok(samples) => match gpu_utilization(&samples) {
                Some(v) => Access::Available(v),
                None => Access::Unavailable {
                    reason: "nenhuma instância de motor de GPU reconhecida".into(),
                },
            },
            Err(e) => Access::Unavailable { reason: e },
        };

        let dedicated = match memory.map(read_array) {
            Some(Ok(samples)) if !samples.is_empty() => Access::Available(
                samples
                    .iter()
                    .filter(|(_, v)| v.is_finite() && *v >= 0.0)
                    .map(|(_, v)| *v as u64)
                    .sum(),
            ),
            Some(Ok(_)) => Access::Unavailable {
                reason: "sem adaptadores reportando memória".into(),
            },
            Some(Err(e)) => Access::Unavailable { reason: e },
            None => Access::Unavailable {
                reason: "contador de memória de GPU indisponível".into(),
            },
        };

        Ok(GpuUsage {
            utilization_percent: utilization,
            dedicated_memory_used_bytes: dedicated,
            source: SOURCE.into(),
        })
    }
}

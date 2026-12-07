//! Leitura de CPU pelo PDH (Performance Data Helper), o mesmo mecanismo do Gerenciador de Tarefas.

use crate::convert::cpu_metric;
use klyn_core::{Metric, SampleWindow};
use klyn_platform::model::{MemoryInfo, UptimeInfo, VolumeInfo};
use klyn_platform::{PlatformError, SystemMetrics};
use std::sync::Mutex;
use std::time::Instant;
use windows::core::w;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

/// `PDH_CSTATUS_VALID_DATA` e `PDH_CSTATUS_NEW_DATA` indicam dado utilizável.
const PDH_CSTATUS_VALID_DATA: u32 = 0;
const PDH_CSTATUS_NEW_DATA: u32 = 1;
const ERROR_SUCCESS: u32 = 0;

struct State {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    last_collect: Option<Instant>,
}

/// Métricas do sistema no Windows.
pub struct WindowsMetrics {
    state: Mutex<State>,
}

// SAFETY: os handles do PDH são ponteiros opacos sem afinidade de thread; todo acesso a eles
// passa pelo `Mutex`, que serializa as chamadas.
unsafe impl Send for WindowsMetrics {}
unsafe impl Sync for WindowsMetrics {}

fn os_error(what: &str, code: u32) -> PlatformError {
    PlatformError::Os(format!("{what} falhou (código PDH 0x{code:08X})"))
}

impl WindowsMetrics {
    pub fn new() -> Result<Self, PlatformError> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: `query` é um ponteiro de saída válido durante a chamada.
        let status = unsafe { PdhOpenQueryW(None, 0, &mut query) };
        if status != ERROR_SUCCESS {
            return Err(os_error("PdhOpenQueryW", status));
        }

        let mut counter = PDH_HCOUNTER::default();
        // SAFETY: `query` foi aberta acima; o caminho é uma string UTF-16 terminada em nulo
        // e `counter` é um ponteiro de saída válido.
        let status = unsafe {
            PdhAddEnglishCounterW(
                query,
                w!("\\Processor Information(_Total)\\% Processor Utility"),
                0,
                &mut counter,
            )
        };
        if status != ERROR_SUCCESS {
            // SAFETY: `query` é um handle aberto por nós e ainda não foi fechado.
            unsafe { PdhCloseQuery(query) };
            return Err(os_error("PdhAddEnglishCounterW", status));
        }

        // A primeira coleta apenas inicializa o contador; o valor só existe a partir da segunda.
        // SAFETY: `query` é um handle válido.
        let status = unsafe { PdhCollectQueryData(query) };
        if status != ERROR_SUCCESS {
            // SAFETY: `query` é um handle aberto por nós e ainda não foi fechado.
            unsafe { PdhCloseQuery(query) };
            return Err(os_error("PdhCollectQueryData", status));
        }

        Ok(Self {
            state: Mutex::new(State {
                query,
                counter,
                last_collect: Some(Instant::now()),
            }),
        })
    }
}

impl Drop for WindowsMetrics {
    fn drop(&mut self) {
        if let Ok(state) = self.state.get_mut() {
            // SAFETY: o handle foi aberto em `new` e só é fechado aqui, uma vez.
            unsafe { PdhCloseQuery(state.query) };
        }
    }
}

impl SystemMetrics for WindowsMetrics {
    fn memory(&self) -> Result<MemoryInfo, PlatformError> {
        crate::sysinfo::memory()
    }

    fn uptime(&self) -> Result<UptimeInfo, PlatformError> {
        crate::sysinfo::uptime()
    }

    fn volumes(&self) -> Result<Vec<VolumeInfo>, PlatformError> {
        crate::sysinfo::volumes()
    }

    fn cpu_usage(&self) -> Result<Metric, PlatformError> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| PlatformError::Os("estado interno do PDH corrompido".into()))?;

        let now = Instant::now();
        let elapsed_ms = state
            .last_collect
            .map(|t| now.duration_since(t).as_millis())
            .unwrap_or(0)
            .clamp(1, u128::from(u32::MAX)) as u32;
        let window =
            SampleWindow::from_millis(elapsed_ms).map_err(|e| PlatformError::Os(e.to_string()))?;

        // Uma falha isolada do contador (ex.: 0x800007D6, denominador negativo quando duas coletas
        // caem no mesmo instante) não pode derrubar a leitura: tenta de novo uma vez e, se
        // persistir, devolve "indisponível" com o motivo; a próxima amostra costuma voltar ao normal.
        let mut last_failure = String::new();
        let mut raw = None;
        let mut failed = true;
        for attempt in 0..2 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
            // SAFETY: `state.query` é um handle válido enquanto `self` existir.
            let status = unsafe { PdhCollectQueryData(state.query) };
            if status != ERROR_SUCCESS {
                last_failure = format!("PdhCollectQueryData falhou (0x{status:08X})");
                continue;
            }
            state.last_collect = Some(Instant::now());
            let mut value = PDH_FMT_COUNTERVALUE::default();
            // SAFETY: `state.counter` pertence a `state.query`; `value` é uma saída válida.
            let status = unsafe {
                PdhGetFormattedCounterValue(state.counter, PDH_FMT_DOUBLE, None, &mut value)
            };
            if status != ERROR_SUCCESS {
                last_failure = format!("PdhGetFormattedCounterValue falhou (0x{status:08X})");
                continue;
            }
            failed = false;
            raw = if value.CStatus == PDH_CSTATUS_VALID_DATA
                || value.CStatus == PDH_CSTATUS_NEW_DATA
            {
                // SAFETY: com `PDH_FMT_DOUBLE` e status válido, o campo ativo é `doubleValue`.
                Some(unsafe { value.Anonymous.doubleValue })
            } else {
                None
            };
            break;
        }
        if failed {
            return Ok(crate::convert::cpu_unavailable(
                window,
                &format!("leitura momentânea do contador falhou: {last_failure}"),
            ));
        }

        Ok(cpu_metric(raw, window))
    }
}

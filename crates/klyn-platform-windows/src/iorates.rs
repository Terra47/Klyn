//! Vazão de disco e de rede pelo PDH, os mesmos contadores do Gerenciador de Tarefas:
//! `PhysicalDisk(_Total)` (leitura/escrita em bytes por segundo) e `Network Interface(*)`
//! (recebido/enviado, somando os adaptadores). Só leitura; sem driver.

use std::sync::Mutex;
use windows::core::{w, PCWSTR};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};

const ERROR_SUCCESS: u32 = 0;
const PDH_MORE_DATA: u32 = 0x800007D2;
const VALID: u32 = 0;
const NEW_DATA: u32 = 1;

/// Uma leitura. Cada campo é `None` quando o contador não respondeu (o motivo vai em `notes`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IoReading {
    pub disk_read_bps: Option<f64>,
    pub disk_write_bps: Option<f64>,
    pub net_down_bps: Option<f64>,
    pub net_up_bps: Option<f64>,
    /// Por que algum campo ficou sem valor (texto curto, em português).
    pub notes: Vec<String>,
}

struct Counter {
    handle: Option<PDH_HCOUNTER>,
    /// Soma as instâncias (rede) em vez de ler um valor único.
    multi: bool,
    failure: Option<String>,
}

struct Inner {
    query: PDH_HQUERY,
    disk_read: Counter,
    disk_write: Counter,
    net_down: Counter,
    net_up: Counter,
    /// O PDH só entrega taxa a partir da segunda coleta.
    collected_once: bool,
}

pub struct WindowsIoRates(Mutex<Inner>);

// SAFETY: os handles do PDH são opacos e sem afinidade de thread; todo acesso passa pelo `Mutex`.
unsafe impl Send for WindowsIoRates {}
unsafe impl Sync for WindowsIoRates {}

fn add(query: PDH_HQUERY, path: PCWSTR, multi: bool) -> Counter {
    let mut handle = PDH_HCOUNTER::default();
    // SAFETY: `query` é válido; `path` é UTF-16 terminado em nulo; `handle` é uma saída válida.
    let status = unsafe { PdhAddEnglishCounterW(query, path, 0, &mut handle) };
    if status == ERROR_SUCCESS {
        Counter {
            handle: Some(handle),
            multi,
            failure: None,
        }
    } else {
        Counter {
            handle: None,
            multi,
            failure: Some(format!("contador indisponível (PDH 0x{status:08X})")),
        }
    }
}

impl WindowsIoRates {
    pub fn new() -> Result<Self, String> {
        let mut query = PDH_HQUERY::default();
        // SAFETY: `query` é uma saída válida.
        let status = unsafe { PdhOpenQueryW(None, 0, &mut query) };
        if status != ERROR_SUCCESS {
            return Err(format!("PdhOpenQueryW falhou (0x{status:08X})"));
        }
        let inner = Inner {
            query,
            disk_read: add(
                query,
                w!("\\PhysicalDisk(_Total)\\Disk Read Bytes/sec"),
                false,
            ),
            disk_write: add(
                query,
                w!("\\PhysicalDisk(_Total)\\Disk Write Bytes/sec"),
                false,
            ),
            net_down: add(
                query,
                w!("\\Network Interface(*)\\Bytes Received/sec"),
                true,
            ),
            net_up: add(query, w!("\\Network Interface(*)\\Bytes Sent/sec"), true),
            collected_once: false,
        };
        Ok(Self(Mutex::new(inner)))
    }

    /// Coleta e devolve as taxas desde a leitura anterior. Na primeira chamada só inicia a medição
    /// (todos os campos `None`, sem nota: a interface mostra "medindo").
    pub fn read(&self) -> Result<IoReading, String> {
        let mut g = self
            .0
            .lock()
            .map_err(|_| "estado interno do PDH corrompido".to_owned())?;
        // SAFETY: a consulta é válida enquanto `self` existir.
        let status = unsafe { PdhCollectQueryData(g.query) };
        if status != ERROR_SUCCESS {
            return Err(format!("PdhCollectQueryData falhou (0x{status:08X})"));
        }
        if !g.collected_once {
            g.collected_once = true;
            return Ok(IoReading::default());
        }
        let mut notes = Vec::new();
        let mut value = |label: &str, c: &Counter| -> Option<f64> {
            if let Some(f) = &c.failure {
                notes.push(format!("{label}: {f}"));
                return None;
            }
            let h = c.handle?;
            let r = if c.multi { sum_instances(h) } else { single(h) };
            if r.is_none() {
                notes.push(format!("{label}: sem leitura agora"));
            }
            r
        };
        Ok(IoReading {
            disk_read_bps: value("leitura de disco", &g.disk_read),
            disk_write_bps: value("escrita em disco", &g.disk_write),
            net_down_bps: value("download", &g.net_down),
            net_up_bps: value("upload", &g.net_up),
            notes,
        })
    }
}

fn single(h: PDH_HCOUNTER) -> Option<f64> {
    let mut v = PDH_FMT_COUNTERVALUE::default();
    // SAFETY: `h` pertence à consulta aberta; `v` é uma saída válida.
    let status = unsafe { PdhGetFormattedCounterValue(h, PDH_FMT_DOUBLE, None, &mut v) };
    if status != ERROR_SUCCESS || !(v.CStatus == VALID || v.CStatus == NEW_DATA) {
        return None;
    }
    // SAFETY: com `PDH_FMT_DOUBLE` e status válido, o campo ativo é `doubleValue`.
    let d = unsafe { v.Anonymous.doubleValue };
    (d.is_finite() && d >= 0.0).then_some(d)
}

/// Soma o valor de todas as instâncias de um contador com curinga (todos os adaptadores).
fn sum_instances(h: PDH_HCOUNTER) -> Option<f64> {
    let mut bytes = 0u32;
    let mut count = 0u32;
    // SAFETY: primeira chamada só mede o tamanho (buffer nulo); `bytes` e `count` são saídas válidas.
    let status =
        unsafe { PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE, &mut bytes, &mut count, None) };
    if status != PDH_MORE_DATA || bytes == 0 {
        return None;
    }
    let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    let mut buf: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> =
        vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (bytes as usize).div_ceil(item)];
    // SAFETY: `buf` tem ao menos `bytes` bytes, alinhado ao tipo do item; o PDH escreve até `bytes`.
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            h,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            Some(buf.as_mut_ptr()),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let mut total = 0.0;
    let mut any = false;
    for it in buf.iter().take(count as usize) {
        if it.FmtValue.CStatus == VALID || it.FmtValue.CStatus == NEW_DATA {
            // SAFETY: formato `PDH_FMT_DOUBLE` com status válido: campo ativo é `doubleValue`.
            let d = unsafe { it.FmtValue.Anonymous.doubleValue };
            if d.is_finite() && d >= 0.0 {
                total += d;
                any = true;
            }
        }
    }
    any.then_some(total)
}

impl Drop for WindowsIoRates {
    fn drop(&mut self) {
        if let Ok(g) = self.0.get_mut() {
            // SAFETY: a consulta foi aberta em `new` e só é fechada aqui, uma vez.
            unsafe { PdhCloseQuery(g.query) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_reading_has_disk_and_network_values() {
        let io = WindowsIoRates::new().expect("PDH");
        assert_eq!(io.read().expect("1ª"), IoReading::default());
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let r = io.read().expect("2ª");
        // Disco sempre existe no Windows; zero é um valor válido, ausência não é.
        assert!(r.disk_read_bps.is_some(), "{:?}", r.notes);
        assert!(r.disk_write_bps.is_some(), "{:?}", r.notes);
        // Rede pode não existir em runner sem adaptador, mas então precisa vir com o motivo.
        if r.net_down_bps.is_none() || r.net_up_bps.is_none() {
            assert!(!r.notes.is_empty());
        }
        println!("{r:?}");
    }
}

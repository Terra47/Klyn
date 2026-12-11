//! Vazão de disco e de rede para os indicadores do Desempenho. A leitura vem do PDH (mesmos
//! contadores do Gerenciador de Tarefas); sem leitura o campo fica vazio, nunca um número inventado.

use serde::Serialize;
use specta::Type;
#[cfg(any(windows, target_os = "linux"))]
use std::sync::Mutex;
use tauri::State;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IoRatesDto {
    /// Bytes por segundo desde a leitura anterior. `None` = sem leitura.
    pub disk_read_bps: Option<f64>,
    pub disk_write_bps: Option<f64>,
    pub net_down_bps: Option<f64>,
    pub net_up_bps: Option<f64>,
    /// Primeira leitura: a taxa só existe a partir da segunda.
    pub measuring: bool,
    /// Por que algum campo ficou sem valor.
    pub notes: Vec<String>,
}

#[cfg(windows)]
type Source = klyn_platform_windows::WindowsIoRates;
#[cfg(target_os = "linux")]
type Source = klyn_platform_linux::LinuxIoRates;

#[derive(Default)]
pub struct IoState {
    #[cfg(any(windows, target_os = "linux"))]
    source: Mutex<Option<Source>>,
}

#[cfg(any(windows, target_os = "linux"))]
fn read(state: &IoState) -> Result<IoRatesDto, String> {
    let mut g = state.source.lock().unwrap_or_else(|p| p.into_inner());
    if g.is_none() {
        *g = Some(Source::new()?);
    }
    let r = g.as_ref().ok_or("leitura indisponível")?.read()?;
    let measuring = r.disk_read_bps.is_none()
        && r.disk_write_bps.is_none()
        && r.net_down_bps.is_none()
        && r.net_up_bps.is_none()
        && r.notes.is_empty();
    Ok(IoRatesDto {
        disk_read_bps: r.disk_read_bps,
        disk_write_bps: r.disk_write_bps,
        net_down_bps: r.net_down_bps,
        net_up_bps: r.net_up_bps,
        measuring,
        notes: r.notes,
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read(state: &IoState) -> Result<IoRatesDto, String> {
    let _ = state;
    Err("a leitura de disco e rede não existe nesta plataforma".into())
}

/// Vazão de disco (leitura e escrita) e de rede (download e upload) agora.
#[tauri::command]
#[specta::specta]
pub async fn io_rates(state: State<'_, IoState>) -> Result<IoRatesDto, String> {
    read(&state)
}

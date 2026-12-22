//! GPU e memória de vídeo por processo (Linux, pelo fdinfo do DRM). Fora do Linux o comando
//! responde que não há leitura, sem valores simulados.

use serde::Serialize;
use specta::Type;
#[cfg(target_os = "linux")]
use std::sync::Mutex;
use tauri::State;

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GpuProcessDto {
    pub pid: u32,
    pub name: String,
    /// Motor mais ocupado do processo, de 0 a 100. `None` até haver duas leituras.
    pub utilization_percent: Option<f64>,
    /// Memória de vídeo dedicada em uso, em bytes. `None` se o driver não informa.
    pub vram_bytes: Option<f64>,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GpuProcessesDto {
    pub processes: Vec<GpuProcessDto>,
    /// Primeira leitura: a porcentagem só existe a partir da segunda.
    pub measuring: bool,
    /// Processos de outros usuários que o sistema não deixou ler.
    pub denied: u32,
}

#[derive(Default)]
pub struct GpuProcState {
    #[cfg(target_os = "linux")]
    source: Mutex<Option<klyn_platform_linux::LinuxGpuProcesses>>,
}

#[cfg(target_os = "linux")]
fn read(state: &GpuProcState) -> Result<GpuProcessesDto, String> {
    let mut g = state.source.lock().unwrap_or_else(|p| p.into_inner());
    if g.is_none() {
        *g = Some(klyn_platform_linux::LinuxGpuProcesses::new()?);
    }
    let r = g.as_ref().ok_or("leitura indisponível")?.read()?;
    Ok(GpuProcessesDto {
        processes: r
            .processes
            .into_iter()
            .map(|p| GpuProcessDto {
                pid: p.pid,
                name: p.name,
                utilization_percent: p.utilization_percent,
                vram_bytes: p.vram_bytes.map(|b| b as f64),
            })
            .collect(),
        measuring: r.measuring,
        denied: r.denied,
    })
}

#[cfg(not(target_os = "linux"))]
fn read(state: &GpuProcState) -> Result<GpuProcessesDto, String> {
    let _ = state;
    Err("GPU por processo ainda não existe nesta plataforma".into())
}

/// Processos que usam a GPU agora, com uso do motor mais ocupado e memória de vídeo.
#[tauri::command]
#[specta::specta]
pub async fn gpu_processes(state: State<'_, GpuProcState>) -> Result<GpuProcessesDto, String> {
    read(&state)
}

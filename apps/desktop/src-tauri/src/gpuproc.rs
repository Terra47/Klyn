//! GPU e memória de vídeo por processo: no Linux pelo fdinfo do DRM, no Windows pelos contadores
//! "GPU Engine" e "GPU Process Memory" do PDH. Em outros sistemas o comando responde que não há
//! leitura, sem valores simulados.

use serde::Serialize;
use specta::Type;
#[cfg(target_os = "linux")]
use std::sync::Mutex;

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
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

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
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

/// Windows: duas coletas do PDH com um intervalo curto entre elas, então o valor já vem medido.
#[cfg(windows)]
fn read(_state: &GpuProcState) -> Result<GpuProcessesDto, String> {
    let mut procs = klyn_platform_windows::gpu_processes::read()?;
    procs.retain(|p| {
        p.utilization_percent.is_some_and(|u| u > 0.0) || p.vram_bytes.is_some_and(|b| b > 0)
    });
    procs.sort_by(|a, b| {
        b.utilization_percent
            .partial_cmp(&a.utilization_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.vram_bytes.cmp(&a.vram_bytes))
    });
    let names: std::collections::HashMap<u32, String> = crate::platform::process_source()
        .processes()
        .map(|l| l.into_iter().map(|p| (p.pid, p.image_name)).collect())
        .unwrap_or_default();
    Ok(GpuProcessesDto {
        processes: procs
            .into_iter()
            .map(|p| GpuProcessDto {
                pid: p.pid,
                name: names.get(&p.pid).cloned().unwrap_or_default(),
                utilization_percent: p.utilization_percent,
                vram_bytes: p.vram_bytes.map(|b| b as f64),
            })
            .collect(),
        measuring: false,
        denied: 0,
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read(state: &GpuProcState) -> Result<GpuProcessesDto, String> {
    let _ = state;
    Err("GPU por processo ainda não existe nesta plataforma".into())
}

/// Processos que usam a GPU agora, com uso do motor mais ocupado e memória de vídeo.
#[tauri::command]
#[specta::specta]
pub async fn gpu_processes(app: tauri::AppHandle) -> Result<GpuProcessesDto, String> {
    // A leitura dorme entre duas coletas (Windows): roda fora do laço do runtime.
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        read(&app.state::<GpuProcState>())
    })
    .await
    .map_err(|e| e.to_string())?
}

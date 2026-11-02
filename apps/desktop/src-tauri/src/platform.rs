//! Escolhe o adaptador de sistema da plataforma atual.

#[cfg(not(windows))]
use klyn_core::Metric;
#[cfg(not(windows))]
use klyn_platform::model::{MemoryInfo, UptimeInfo, VolumeInfo};
use klyn_platform::{GpuSource, PlatformError, ProcessSource, SystemMetrics};

#[cfg(windows)]
pub fn system_metrics() -> Result<Box<dyn SystemMetrics>, PlatformError> {
    Ok(Box::new(klyn_platform_windows::WindowsMetrics::new()?))
}

/// Em plataformas ainda sem adaptador, a leitura falha de forma explícita, sem valores simulados.
#[cfg(not(windows))]
pub fn system_metrics() -> Result<Box<dyn SystemMetrics>, PlatformError> {
    Ok(Box::new(Unsupported))
}

#[cfg(not(windows))]
struct Unsupported;

#[cfg(not(windows))]
impl SystemMetrics for Unsupported {
    fn cpu_usage(&self) -> Result<Metric, PlatformError> {
        Err(PlatformError::Unsupported(
            "leitura de CPU nesta plataforma",
        ))
    }

    fn memory(&self) -> Result<MemoryInfo, PlatformError> {
        Err(PlatformError::Unsupported(
            "leitura de memória nesta plataforma",
        ))
    }

    fn uptime(&self) -> Result<UptimeInfo, PlatformError> {
        Err(PlatformError::Unsupported("tempo ligado nesta plataforma"))
    }

    fn volumes(&self) -> Result<Vec<VolumeInfo>, PlatformError> {
        Err(PlatformError::Unsupported("volumes nesta plataforma"))
    }
}

#[cfg(windows)]
pub fn gpu_source() -> Box<dyn GpuSource> {
    Box::new(klyn_platform_windows::WindowsGpu)
}

#[cfg(not(windows))]
pub fn gpu_source() -> Box<dyn GpuSource> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl GpuSource for Unsupported {
    fn gpu_usage(&self) -> Result<klyn_platform::model::GpuUsage, PlatformError> {
        Err(PlatformError::Unsupported(
            "leitura de GPU nesta plataforma",
        ))
    }
}

#[cfg(windows)]
pub fn process_source() -> Box<dyn ProcessSource> {
    Box::new(klyn_platform_windows::WindowsProcesses)
}

#[cfg(not(windows))]
pub fn process_source() -> Box<dyn ProcessSource> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl ProcessSource for Unsupported {
    fn processes(&self) -> Result<Vec<klyn_platform::model::ProcessInfo>, PlatformError> {
        Err(PlatformError::Unsupported(
            "lista de processos nesta plataforma",
        ))
    }
}

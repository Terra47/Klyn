//! Escolhe o adaptador de sistema da plataforma atual.

#[cfg(not(windows))]
use klyn_core::Metric;
use klyn_platform::{PlatformError, SystemMetrics};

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
}

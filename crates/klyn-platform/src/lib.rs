//! Portas (traits) que o núcleo usa para falar com o sistema operacional.
//! Cada SO fornece um adaptador (`klyn-platform-windows`, `klyn-platform-linux`).

use klyn_core::Metric;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("recurso não suportado nesta plataforma: {0}")]
    Unsupported(&'static str),
    #[error("falha ao ler o sistema: {0}")]
    Os(String),
}

/// Leituras de métricas do sistema. Retorna `Metric` com valor medido ou indisponível,
/// nunca um valor estimado sem rótulo.
pub trait SystemMetrics: Send + Sync {
    /// Uso de CPU agregado, médio sobre a janela desde a última chamada.
    fn cpu_usage(&self) -> Result<Metric, PlatformError>;
}

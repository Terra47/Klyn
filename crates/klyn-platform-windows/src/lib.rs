//! Adaptador Windows das portas de `klyn-platform`.
//!
//! A conversão de valores brutos em `Metric` (módulo `convert`) é independente de SO e testada
//! em qualquer plataforma. A leitura via PDH (módulo `pdh`) só compila no Windows.

pub mod convert;

#[cfg(windows)]
mod pdh;

#[cfg(windows)]
pub use pdh::WindowsMetrics;

//! Distribuição do Klyn: feed de versões, download verificado e extração segura.
//!
//! Esta é a única crate do projeto que acessa a rede. O aplicativo principal não depende dela.

pub mod download;
pub mod error;
pub mod extract;
pub mod feed;
pub mod install;
pub mod paths;

pub use error::DistError;

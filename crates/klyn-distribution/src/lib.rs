//! Distribuição do Klyn: feed de versões, download verificado, instalação e atualização.
//!
//! Esta é a única crate do projeto que acessa a rede. O aplicativo principal não depende dela.

pub mod download;
pub mod error;
pub mod extract;
pub mod feed;
pub mod install;
pub mod integrity;
pub mod launch;
pub mod paths;
pub mod process;
pub mod shortcuts;
pub mod state;

pub use error::DistError;

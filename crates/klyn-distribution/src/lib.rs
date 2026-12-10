//! Distribuição do Klyn: feed de versões, download verificado e extração segura.
//!
//! Esta é a única crate do projeto que acessa a rede. O aplicativo principal não depende dela.
//! Tudo roda em modo usuário, no Windows e no Linux.

pub mod download;
pub mod error;
pub mod extract;
pub mod feed;
pub mod install;
pub mod integration;
pub mod integrity;
pub mod paths;
pub mod process;
pub mod settings;
pub mod state;
pub mod uninstall;

pub use error::DistError;

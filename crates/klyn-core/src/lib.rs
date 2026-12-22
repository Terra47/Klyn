//! Núcleo de domínio do Klyn. Não depende de nenhum SO nem de nenhum outro crate do projeto.

pub mod autoclean;
pub mod battery;
pub mod bg_alerts;
pub mod cleanup;
pub mod disk;
mod error;
pub mod events;
pub mod findings;
pub mod focus;
pub mod game_session;
pub mod growth;
pub mod hash;
pub mod history;
pub mod memory;
pub mod memory_trend;
mod metric;
pub mod overlay;
pub mod path;
pub mod plan;
pub mod policy;
pub mod process_cpu;
pub mod quarantine;
pub mod relief;
pub mod residue;
pub mod rtss;
pub mod smart;
pub mod temperature;

pub use error::{CoreError, Result};
pub use metric::{Availability, Metric, MetricKind, SampleWindow, Source, Unit};

//! Núcleo de domínio do Klyn. Não depende de nenhum SO nem de nenhum outro crate do projeto.

mod error;
pub mod findings;
pub mod history;
mod metric;
pub mod path;
pub mod plan;
pub mod policy;

pub use error::{CoreError, Result};
pub use metric::{Availability, Metric, MetricKind, SampleWindow, Source, Unit};

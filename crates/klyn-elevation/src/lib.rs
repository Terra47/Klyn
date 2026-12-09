//! Protocolo entre o app (sem privilégio) e o `klyn-helper` (elevado), e a lógica do auxiliar
//! que não depende de SO: revalidação do plano e execução item a item.
//!
//! Regras (KLYN_GUIDE.md, seção 10.2): só planos tipados; o helper não confia no que recebe e revalida cada item
//! com as políticas do núcleo; o resultado é item a item.

pub mod frame;
pub mod protocol;
pub mod run;

pub use protocol::{Request, Response, PROTOCOL_VERSION};
pub use run::{run_request, ItemExecutor};

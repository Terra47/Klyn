use thiserror::Error;

pub type Result<T> = std::result::Result<T, CoreError>;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CoreError {
    #[error("valor fora do intervalo permitido: {0}")]
    OutOfRange(String),
    #[error("a janela de amostragem deve ser maior que zero")]
    EmptyWindow,
}

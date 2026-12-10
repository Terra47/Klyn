use std::path::PathBuf;

/// Falhas de distribuição. As mensagens são mostradas ao usuário pelo launcher.
#[derive(Debug, thiserror::Error)]
pub enum DistError {
    #[error("feed inválido: {0}")]
    Feed(String),
    #[error("versão inválida \"{0}\"")]
    Version(String),
    #[error("endereço recusado (só HTTPS é aceito; http apenas para localhost): {0}")]
    InsecureUrl(String),
    #[error("falha de rede: {0}")]
    Network(String),
    #[error("o servidor enviou {received} bytes, o feed declara {expected}")]
    SizeMismatch { expected: u64, received: u64 },
    #[error("o arquivo baixado não confere com o SHA-256 do feed")]
    HashMismatch,
    #[error("o pacote tenta gravar fora da pasta de destino: {0}")]
    UnsafeEntry(String),
    #[error("o pacote excede o limite de {0}")]
    LimitExceeded(&'static str),
    #[error("pacote inválido: {0}")]
    Archive(String),
    #[error("falha ao acessar {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("ainda não há Klyn para {os} {arch}")]
    UnsupportedPlatform { os: String, arch: String },
    #[error("a versão {version} ainda não tem build publicada para {target}")]
    NoBuild { target: String, version: String },
    #[error("o pacote não contém o executável {0}")]
    MissingExecutable(String),
    #[error("o Klyn está aberto e não fechou a tempo; feche-o e tente de novo")]
    AppRunning,
    #[error("a instalação foi cancelada")]
    Cancelled,
    #[error("não foi possível descobrir a pasta de dados do usuário")]
    NoDataDir,
}

impl DistError {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        DistError::Io {
            path: path.into(),
            source,
        }
    }
}

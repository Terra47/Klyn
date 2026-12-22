use std::path::PathBuf;

/// Falhas de distribuição. As mensagens são mostradas ao usuário pelo launcher.
#[derive(Debug, thiserror::Error)]
pub enum DistError {
    #[error("feed inválido: {0}")]
    Feed(String),
    #[error("versão inválida \"{0}\"")]
    Version(String),
    #[error("endereço recusado (só HTTPS é aceito): {0}")]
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
    #[error("a instalação foi cancelada")]
    Cancelled,
    #[error("o Klyn está aberto (talvez na bandeja); feche-o e tente de novo")]
    AppInUse,
    #[error("não foi possível descobrir a pasta de dados do usuário")]
    NoDataDir,
}

impl DistError {
    /// Erro ao trocar ou apagar a pasta do app. No Windows, pasta com programa em execução
    /// não pode ser renomeada (acesso negado ou violação de compartilhamento): vira `AppInUse`.
    pub fn app_dir(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        if is_in_use(&source) {
            DistError::AppInUse
        } else {
            DistError::io(path, source)
        }
    }

    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        DistError::Io {
            path: path.into(),
            source,
        }
    }
}

/// 5 = acesso negado, 32 = violação de compartilhamento (arquivo em uso).
#[cfg(windows)]
fn is_in_use(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(5 | 32))
}

#[cfg(not(windows))]
fn is_in_use(_: &std::io::Error) -> bool {
    false
}

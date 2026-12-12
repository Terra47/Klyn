//! Portas (traits) que o núcleo usa para falar com o sistema operacional.
//! Cada SO fornece um adaptador (`klyn-platform-windows`, `klyn-platform-linux`).

pub mod model;
mod quarantine_fs;

pub use quarantine_fs::DiskQuarantine;

use klyn_core::plan::{ApprovedPlan, PlanResult};
use klyn_core::Metric;
use model::{
    BatteryInfo, DirEntry, DiskHealthInfo, EventRecord, GpuUsage, HardwareInfo, InstalledApp,
    MemoryDetail, MemoryInfo, ProcessInfo, ServiceInfo, StartupItem, UptimeInfo, VolumeInfo,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("recurso não suportado nesta plataforma: {0}")]
    Unsupported(&'static str),
    #[error("falha ao ler o sistema: {0}")]
    Os(String),
    #[error("acesso negado pelo sistema")]
    AccessDenied,
    #[error("o usuário recusou a elevação")]
    ElevationDeclined,
    #[error("o auxiliar elevado falhou: {0}")]
    Helper(String),
}

pub type Result<T> = std::result::Result<T, PlatformError>;

/// Leituras de métricas do sistema. Retorna `Metric` com valor medido ou indisponível,
/// nunca um valor estimado sem rótulo.
pub trait SystemMetrics: Send + Sync {
    /// Uso de CPU agregado, médio sobre a janela desde a última chamada.
    fn cpu_usage(&self) -> Result<Metric>;
    /// Memória física: total e em uso, como o sistema reporta.
    fn memory(&self) -> Result<MemoryInfo>;
    /// Tempo desde a inicialização do sistema.
    fn uptime(&self) -> Result<UptimeInfo>;
    /// Volumes montados com espaço total e livre.
    fn volumes(&self) -> Result<Vec<VolumeInfo>>;
}

/// Uso de GPU (contadores do sistema). Indisponível é `Access::Unavailable`, nunca zero.
pub trait GpuSource: Send + Sync {
    fn gpu_usage(&self) -> Result<GpuUsage>;
}

/// Temperaturas de CPU e GPU (somente leitura). Cada fonte falha sozinha, sem derrubar as outras.
pub trait TemperatureSource: Send + Sync {
    fn scan(&self) -> klyn_core::temperature::Scan;
}

/// Memória em detalhe: standby, comprimida, commit, limite de commit e paginação.
pub trait MemoryDetailSource: Send + Sync {
    fn memory_detail(&self) -> Result<MemoryDetail>;
}

/// Saúde dos discos físicos (somente leitura).
pub trait DiskHealthSource: Send + Sync {
    fn disk_health(&self) -> Result<Vec<DiskHealthInfo>>;

    /// Lê a tabela SMART com permissão de administrador, a pedido explícito da pessoa. Só o
    /// Linux precisa disso; no Windows o `disk_health` já faz o que o sistema permite.
    fn disk_health_privileged(&self) -> Result<Vec<DiskHealthInfo>> {
        Err(PlatformError::Unsupported(
            "leitura SMART com permissão elevada",
        ))
    }
}

/// Bateria do equipamento (somente leitura). `None` quando não há bateria (desktop).
pub trait BatterySource: Send + Sync {
    fn battery(&self) -> Result<Option<BatteryInfo>>;
}

/// Eventos críticos e de erro recentes do Log de Eventos (somente leitura).
pub trait EventLogSource: Send + Sync {
    /// Dos últimos 7 dias, no máximo 200 por log, só os campos de `EventRecord`.
    fn critical_events(&self) -> Result<Vec<EventRecord>>;
}

/// Descrição do equipamento (CPU, GPU, memória, discos, placa-mãe, BIOS, sistema).
pub trait HardwareSource: Send + Sync {
    fn hardware(&self) -> Result<HardwareInfo>;
}

/// Lista de processos. Campos que o SO nega são marcados explicitamente
/// (`Access::Denied`), nunca preenchidos com zero.
pub trait ProcessSource: Send + Sync {
    fn processes(&self) -> Result<Vec<ProcessInfo>>;
}

/// Leitura (somente leitura) de diretórios, para medir e listar candidatos à limpeza.
/// Nunca segue links simbólicos/junctions: eles aparecem como entradas `is_link`.
pub trait FileSystemScanner: Send + Sync {
    fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>>;
}

/// Abre arquivos só para leitura (para comparar conteúdo ao procurar duplicados). Nunca escreve.
pub trait FileOpener: Send + Sync {
    fn open(&self, path: &str) -> Result<Box<dyn std::io::Read + Send>>;
}

/// Implementação comum a todos os sistemas: `std::fs`, somente leitura.
#[derive(Debug, Default)]
pub struct StdFileOpener;

impl FileOpener for StdFileOpener {
    fn open(&self, path: &str) -> Result<Box<dyn std::io::Read + Send>> {
        std::fs::File::open(path)
            .map(|f| Box::new(f) as Box<dyn std::io::Read + Send>)
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::PermissionDenied => PlatformError::AccessDenied,
                _ => PlatformError::Os(format!("não foi possível abrir o arquivo: {e}")),
            })
    }
}

/// O que o adaptador guardou na quarentena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moved {
    pub is_dir: bool,
    /// Soma dos tamanhos dos arquivos movidos, como o sistema informa.
    pub bytes: u64,
}

/// Movimentação de itens para a quarentena do Klyn e de volta. Nunca segue links: um link no
/// próprio alvo é recusado; links dentro de uma pasta movem-se como entradas, sem entrar neles.
pub trait QuarantineFs: Send + Sync {
    /// Move `source` para `stored` (cria as pastas de `stored`; recusa se já existe).
    /// Falha, sem alterar nada, se o destino está em outro volume.
    fn move_in(&self, source: &str, stored: &str) -> Result<Moved>;
    /// Devolve `stored` ao lugar de origem. Recusa se `original` já existe (nunca sobrescreve).
    fn move_out(&self, stored: &str, original: &str) -> Result<()>;
    /// Apaga de vez um item guardado (fim do prazo).
    fn remove_stored(&self, stored: &str) -> Result<()>;
}

/// Itens de inicialização (pasta Startup, chaves Run, tarefas de logon).
pub trait StartupRegistry: Send + Sync {
    fn startup_items(&self) -> Result<Vec<StartupItem>>;
}

/// Serviços do sistema (leitura).
pub trait ServiceControl: Send + Sync {
    fn services(&self) -> Result<Vec<ServiceInfo>>;
}

/// Aplicativos instalados (leitura).
pub trait AppInventory: Send + Sync {
    fn installed_apps(&self) -> Result<Vec<InstalledApp>>;
}

/// Execução de um plano aprovado com privilégios elevados (UAC por operação).
/// O executor deve revalidar cada item antes de agir.
pub trait Elevation: Send + Sync {
    /// `strongly_confirmed`: itens que o usuário confirmou de forma reforçada; o auxiliar
    /// revalida e recusa o plano se faltar alguma confirmação.
    fn execute(&self, plan: &ApprovedPlan, strongly_confirmed: &[u32]) -> Result<PlanResult>;
}

/// Separa uma linha de comando de desinstalação (`"C:\\x\\u.exe" /S` ou `MsiExec.exe /X{...}`)
/// em programa e argumentos brutos. Sem shell: o chamador executa o programa diretamente.
pub fn split_command_line(line: &str) -> Option<(String, String)> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix('"') {
        let end = rest.find('"')?;
        let (exe, args) = rest.split_at(end);
        let exe = exe.trim();
        return (!exe.is_empty()).then(|| (exe.to_owned(), args[1..].trim().to_owned()));
    }
    let lower = line.to_lowercase();
    let end = lower.find(".exe")? + 4;
    let exe = line[..end].trim();
    let boundary = line[end..].chars().next().is_none_or(char::is_whitespace);
    (!exe.is_empty() && boundary).then(|| (exe.to_owned(), line[end..].trim().to_owned()))
}

/// Troca `%VAR%` pelo valor da variável de ambiente; variável desconhecida deixa o texto como está.
pub fn expand_env_vars(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push('%');
                rest = after;
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Caminho do programa citado em uma linha de comando de inicialização (variáveis `%X%`
/// expandidas). Sem executar nada.
pub fn exe_of_command(command: &str) -> Option<String> {
    split_command_line(&expand_env_vars(command)).map(|(exe, _)| exe)
}

#[cfg(test)]
mod command_line_tests {
    use super::{exe_of_command, expand_env_vars, split_command_line};

    #[test]
    fn expands_known_and_keeps_unknown() {
        std::env::set_var("KLYN_TEST_VAR", "C:\\X");
        assert_eq!(expand_env_vars("%KLYN_TEST_VAR%\\a.exe"), "C:\\X\\a.exe");
        assert_eq!(
            expand_env_vars("%KLYN_NAO_EXISTE%\\a.exe"),
            "%KLYN_NAO_EXISTE%\\a.exe"
        );
        assert_eq!(expand_env_vars("50% de desconto"), "50% de desconto");
        assert_eq!(
            exe_of_command("\"%KLYN_TEST_VAR%\\a.exe\" -x"),
            Some("C:\\X\\a.exe".into())
        );
    }

    #[test]
    fn splits_quoted_program() {
        assert_eq!(
            split_command_line(r#""C:\Program Files\Foo\unins000.exe" /SILENT"#),
            Some((
                r"C:\Program Files\Foo\unins000.exe".into(),
                "/SILENT".into()
            ))
        );
    }

    #[test]
    fn splits_unquoted_msiexec() {
        assert_eq!(
            split_command_line("MsiExec.exe /X{ABC-123}"),
            Some(("MsiExec.exe".into(), "/X{ABC-123}".into()))
        );
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(split_command_line(""), None);
        assert_eq!(split_command_line("sem-programa"), None);
        assert_eq!(split_command_line(r#""" /x"#), None);
        assert_eq!(split_command_line("foo.exebar /x"), None);
    }

    /// Entradas aleatórias (determinísticas) nunca podem causar pânico.
    #[test]
    fn random_command_lines_never_panic() {
        let mut seed: u64 = 0x1234_5678_9ABC_DEF1;
        let alphabet: Vec<char> = "\"' %\\:/.exeABC$~()\u{e9}".chars().collect();
        for _ in 0..3000 {
            let mut s = String::new();
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let len = (seed >> 40) as usize % 120;
            for _ in 0..len {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                s.push(alphabet[(seed >> 33) as usize % alphabet.len()]);
            }
            let _ = split_command_line(&s);
            let _ = expand_env_vars(&s);
            let _ = exe_of_command(&s);
        }
    }
}

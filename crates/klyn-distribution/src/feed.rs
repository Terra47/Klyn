//! Formato do `feed.json` publicado na raiz do repositório e comparação de versões.

use std::collections::BTreeMap;

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::DistError;

/// Pacote da versão mais recente para uma plataforma.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub url: String,
    /// SHA-256 do arquivo, 64 dígitos hexadecimais.
    pub sha256: String,
    pub size_bytes: u64,
    /// Nome do executável dentro do pacote (`Klyn.exe` no Windows, `klyn` no Linux).
    pub executable: String,
}

/// Plataformas que o launcher sabe instalar. A chave tem o formato `<sistema>-<arquitetura>`.
pub const KNOWN_TARGETS: [&str; 2] = ["windows-x86_64", "linux-x86_64"];

/// Chave da plataforma em que o launcher está rodando, ou `None` se não for suportada.
pub fn target_key() -> Option<&'static str> {
    key_for(std::env::consts::OS, std::env::consts::ARCH)
}

pub(crate) fn key_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("windows-x86_64"),
        ("linux", "x86_64") => Some("linux-x86_64"),
        _ => None,
    }
}

/// Aviso exibido no launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewsItem {
    pub id: String,
    pub title: String,
    /// Data no formato AAAA-MM-DD.
    pub date: String,
    #[serde(default)]
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feed {
    pub latest_version: String,
    /// Versão mínima do launcher capaz de instalar este pacote.
    pub min_launcher_version: String,
    /// Pacotes por plataforma, indexados por `windows-x86_64`, `linux-x86_64` e assim por diante.
    pub targets: BTreeMap<String, Target>,
    #[serde(default)]
    pub news: Vec<NewsItem>,
}

impl Feed {
    /// Pacote da plataforma atual. Explica o motivo quando não existe: sistema sem suporte
    /// ou versão ainda sem build publicada para ele.
    pub fn current_target(&self) -> Result<(&'static str, &Target), DistError> {
        let key = target_key().ok_or_else(|| DistError::UnsupportedPlatform {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
        })?;
        self.target(key).map(|t| (key, t))
    }

    pub fn target(&self, key: &str) -> Result<&Target, DistError> {
        self.targets.get(key).ok_or_else(|| DistError::NoBuild {
            target: key.to_string(),
            version: self.latest_version.clone(),
        })
    }
}

/// Interpreta e valida o feed. Rejeita versões fora do SemVer, SHA-256 malformado, tamanho
/// zero e endereços que não sejam HTTPS.
pub fn parse_feed(json: &str) -> Result<Feed, DistError> {
    let feed: Feed = serde_json::from_str(json).map_err(|e| DistError::Feed(e.to_string()))?;
    parse_version(&feed.latest_version)?;
    parse_version(&feed.min_launcher_version)?;
    if feed.targets.is_empty() {
        return Err(DistError::Feed("targets não pode ficar vazio".into()));
    }
    for (key, t) in &feed.targets {
        if !KNOWN_TARGETS.contains(&key.as_str()) {
            return Err(DistError::Feed(format!("plataforma desconhecida: {key}")));
        }
        if !is_sha256_hex(&t.sha256) {
            return Err(DistError::Feed(format!(
                "{key}: sha256 deve ter 64 dígitos hexadecimais"
            )));
        }
        if t.size_bytes == 0 {
            return Err(DistError::Feed(format!(
                "{key}: size_bytes deve ser maior que zero"
            )));
        }
        if !is_plain_file_name(&t.executable) {
            return Err(DistError::Feed(format!(
                "{key}: executable deve ser só o nome do arquivo"
            )));
        }
        require_secure_url(&t.url)?;
    }
    Ok(feed)
}

pub fn parse_version(text: &str) -> Result<Version, DistError> {
    Version::parse(text.trim()).map_err(|_| DistError::Version(text.to_string()))
}

/// `true` se `latest` é estritamente maior que `current` (comparação numérica por campo,
/// de modo que 0.10.0 é maior que 0.9.0).
pub fn is_newer(current: &str, latest: &str) -> Result<bool, DistError> {
    Ok(parse_version(latest)? > parse_version(current)?)
}

/// `true` se o launcher em `launcher_version` atende ao mínimo exigido pelo feed.
pub fn launcher_supported(launcher_version: &str, feed: &Feed) -> Result<bool, DistError> {
    Ok(parse_version(launcher_version)? >= parse_version(&feed.min_launcher_version)?)
}

/// Aceita `https://` sempre e `http://` só quando o host é a própria máquina (localhost,
/// 127.0.0.1 ou [::1]), para testes locais sem rede.
pub(crate) fn require_secure_url(url: &str) -> Result<(), DistError> {
    if require_https(url).is_ok() || is_loopback_http(url) {
        Ok(())
    } else {
        Err(DistError::InsecureUrl(url.to_string()))
    }
}

/// `true` para `http://` apontando para localhost, 127.0.0.1 ou [::1].
pub fn is_loopback_http(url: &str) -> bool {
    let Some(rest) = url
        .get(.."http://".len())
        .filter(|p| p.eq_ignore_ascii_case("http://"))
        .map(|_| &url["http://".len()..])
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    let host = if let Some(v6) = authority.strip_prefix('[') {
        match v6.split_once(']') {
            Some((h, tail)) if tail.is_empty() || tail.starts_with(':') => h,
            _ => return false,
        }
    } else {
        authority.split(':').next().unwrap_or("")
    };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

/// Endereço do feed: o padrão, ou o valor de `KLYN_FEED_URL` se (e só se) apontar para a
/// própria máquina por http. Qualquer outro valor é ignorado, para que uma variável de
/// ambiente não redirecione o launcher para um servidor de fora.
pub fn resolve_feed_url(default: &str, override_value: Option<&str>) -> String {
    match override_value.map(str::trim) {
        Some(v) if is_loopback_http(v) => v.to_string(),
        _ => default.to_string(),
    }
}

pub(crate) fn require_https(url: &str) -> Result<(), DistError> {
    if url.len() > "https://".len() && url[.."https://".len()].eq_ignore_ascii_case("https://") {
        Ok(())
    } else {
        Err(DistError::InsecureUrl(url.to_string()))
    }
}

/// Nome simples de arquivo: sem separadores, sem `..` e sem caracteres de controle.
fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{
        "latest_version": "0.11.0",
        "min_launcher_version": "0.1.0",
        "targets": {
            "windows-x86_64": {
                "url": "https://example.org/klyn-0.11.0-windows-x64.zip",
                "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
                "size_bytes": 1234,
                "executable": "Klyn.exe"
            },
            "linux-x86_64": {
                "url": "https://example.org/klyn-0.11.0-linux-x64.zip",
                "sha256": "1111111111111111111111111111111111111111111111111111111111111111",
                "size_bytes": 4321,
                "executable": "klyn"
            }
        },
        "news": [{"id": "n1", "title": "Novidade", "date": "2026-12-09"}]
    }"#;

    #[test]
    fn parses_a_valid_feed() {
        let feed = parse_feed(GOOD).unwrap();
        assert_eq!(feed.latest_version, "0.11.0");
        assert_eq!(feed.news.len(), 1);
        assert_eq!(feed.news[0].body, "");
    }

    #[test]
    fn repository_example_feed_is_valid() {
        let text = include_str!("../../../docs/distribution/feed.example.json");
        assert!(parse_feed(text).is_ok());
    }

    #[test]
    fn rejects_bad_fields() {
        let bad_hash = GOOD.replace(
            "0000000000000000000000000000000000000000000000000000000000000000",
            "abc",
        );
        assert!(parse_feed(&bad_hash).is_err());
        assert!(parse_feed(&GOOD.replace("https://", "http://")).is_err());
        assert!(parse_feed(&GOOD.replace("\"0.11.0\"", "\"onze\"")).is_err());
        assert!(parse_feed(&GOOD.replace("1234", "0")).is_err());
        assert!(parse_feed("{}").is_err());
    }

    #[test]
    fn rejects_unknown_platform_and_unsafe_executable() {
        assert!(parse_feed(&GOOD.replace("linux-x86_64", "macos-arm64")).is_err());
        assert!(parse_feed(&GOOD.replace("\"klyn\"", "\"../klyn\"")).is_err());
        assert!(parse_feed(&GOOD.replace("\"Klyn.exe\"", "\"pasta\\\\Klyn.exe\"")).is_err());
        assert!(parse_feed(&GOOD.replace("\"klyn\"", "\"\"")).is_err());
    }

    #[test]
    fn picks_the_target_per_platform_and_reports_missing_builds() {
        assert_eq!(key_for("windows", "x86_64"), Some("windows-x86_64"));
        assert_eq!(key_for("linux", "x86_64"), Some("linux-x86_64"));
        assert_eq!(key_for("linux", "aarch64"), None);
        assert_eq!(key_for("macos", "x86_64"), None);
        let feed = parse_feed(GOOD).unwrap();
        assert_eq!(
            feed.target("windows-x86_64").unwrap().executable,
            "Klyn.exe"
        );
        assert_eq!(feed.target("linux-x86_64").unwrap().executable, "klyn");
        let mut feed = feed;
        feed.targets.remove("linux-x86_64");
        let err = feed.target("linux-x86_64").unwrap_err().to_string();
        assert!(err.contains("linux-x86_64") && err.contains("0.11.0"));
    }

    #[test]
    fn compares_versions_numerically_not_as_text() {
        assert!(is_newer("0.9.0", "0.10.0").unwrap());
        assert!(!is_newer("0.10.0", "0.9.0").unwrap());
        assert!(!is_newer("1.2.3", "1.2.3").unwrap());
        assert!(is_newer("1.0.0-beta.1", "1.0.0").unwrap());
        assert!(is_newer("1.0", "1.1").is_err());
    }

    #[test]
    fn checks_minimum_launcher() {
        let feed = parse_feed(&GOOD.replace("\"0.1.0\"", "\"0.3.0\"")).unwrap();
        assert!(launcher_supported("0.3.0", &feed).unwrap());
        assert!(launcher_supported("0.10.0", &feed).unwrap());
        assert!(!launcher_supported("0.2.9", &feed).unwrap());
    }

    #[test]
    fn notas_publicadas_sao_validas_e_sem_travessoes() {
        let text = include_str!("../../../docs/distribution/news.json");
        let news: Vec<NewsItem> = serde_json::from_str(text).unwrap();
        assert!(!news.is_empty());
        for n in news {
            assert!(!n.id.is_empty() && !n.title.is_empty());
            assert!(n.date.len() == 10, "data AAAA-MM-DD: {}", n.date);
            for t in [&n.title, &n.body] {
                assert!(!t.contains('\u{2014}') && !t.contains('\u{2013}'));
            }
        }
    }

    #[test]
    fn feed_publicado_na_raiz_e_valido() {
        let text = include_str!("../../../feed.json");
        let feed = parse_feed(text).unwrap();
        assert!(feed.targets.contains_key("windows-x86_64"));
    }

    #[test]
    fn http_so_para_a_propria_maquina() {
        assert!(is_loopback_http("http://localhost:8080/feed.json"));
        assert!(is_loopback_http("http://127.0.0.1:9/x"));
        assert!(is_loopback_http("http://[::1]:9/x"));
        assert!(!is_loopback_http("http://localhost.evil.com/x"));
        assert!(!is_loopback_http("http://127.0.0.1@evil.com/x"));
        assert!(!is_loopback_http("http://example.com/"));
        assert!(!is_loopback_http("https://localhost/"));
        assert!(require_secure_url("https://example.com/a").is_ok());
        assert!(require_secure_url("http://example.com/a").is_err());
        assert!(require_secure_url("http://localhost:1/a").is_ok());
    }

    #[test]
    fn feed_url_so_aceita_override_local() {
        let d = "https://exemplo.org/feed.json";
        assert_eq!(resolve_feed_url(d, None), d);
        assert_eq!(resolve_feed_url(d, Some("https://outro.org/f.json")), d);
        assert_eq!(resolve_feed_url(d, Some("http://outro.org/f.json")), d);
        assert_eq!(
            resolve_feed_url(d, Some("http://127.0.0.1:7000/feed.json")),
            "http://127.0.0.1:7000/feed.json"
        );
    }
}

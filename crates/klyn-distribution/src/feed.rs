//! Formato do `feed.json` publicado na raiz do repositório e comparação de versões.

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::DistError;

/// Endereço do feed publicado.
pub const DEFAULT_FEED_URL: &str = "https://raw.githubusercontent.com/Terra47/Klyn/main/feed.json";

/// Variável de ambiente que troca o endereço do feed, para testes locais.
pub const FEED_URL_ENV: &str = "KLYN_FEED_URL";

/// Endereço do feed: o da variável `KLYN_FEED_URL`, se definida e não vazia, senão o publicado.
pub fn feed_url() -> String {
    std::env::var(FEED_URL_ENV)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_FEED_URL.to_string())
}

/// Pacote da versão mais recente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Download {
    pub url: String,
    /// SHA-256 do arquivo, 64 dígitos hexadecimais.
    pub sha256: String,
    pub size_bytes: u64,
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
    pub download: Download,
    #[serde(default)]
    pub news: Vec<NewsItem>,
}

/// Interpreta e valida o feed. Rejeita versões fora do SemVer, SHA-256 malformado, tamanho
/// zero e endereços que não sejam HTTPS.
pub fn parse_feed(json: &str) -> Result<Feed, DistError> {
    let feed: Feed = serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .map_err(|e| DistError::Feed(e.to_string()))?;
    parse_version(&feed.latest_version)?;
    parse_version(&feed.min_launcher_version)?;
    if !is_sha256_hex(&feed.download.sha256) {
        return Err(DistError::Feed(
            "sha256 deve ter 64 dígitos hexadecimais".into(),
        ));
    }
    if feed.download.size_bytes == 0 {
        return Err(DistError::Feed("size_bytes deve ser maior que zero".into()));
    }
    require_secure(&feed.download.url)?;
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

/// Aceita HTTPS e, só para testes locais, HTTP em `localhost`, `127.0.0.1` ou `[::1]`.
pub(crate) fn require_secure(url: &str) -> Result<(), DistError> {
    if is_https(url) || is_loopback_http(url) {
        Ok(())
    } else {
        Err(DistError::InsecureUrl(url.to_string()))
    }
}

pub(crate) fn is_https(url: &str) -> bool {
    url.len() > "https://".len() && url[.."https://".len()].eq_ignore_ascii_case("https://")
}

fn is_loopback_http(url: &str) -> bool {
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
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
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
        "download": {
            "url": "https://example.org/klyn-0.11.0.zip",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "size_bytes": 1234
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
    fn plain_http_is_accepted_only_for_loopback() {
        for ok in [
            "http://localhost:8000/f.zip",
            "http://127.0.0.1/f.zip",
            "http://[::1]:80/f.zip",
            "https://example.org/f.zip",
        ] {
            assert!(require_secure(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://example.org/f.zip",
            "http://127.0.0.1@example.org/f.zip",
            "http://localhost.example.org/f.zip",
            "ftp://localhost/f.zip",
            "http://",
        ] {
            assert!(require_secure(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn feed_url_uses_the_environment_override() {
        std::env::remove_var(FEED_URL_ENV);
        assert_eq!(feed_url(), DEFAULT_FEED_URL);
        std::env::set_var(FEED_URL_ENV, " http://localhost:8000/feed.json ");
        assert_eq!(feed_url(), "http://localhost:8000/feed.json");
        std::env::set_var(FEED_URL_ENV, "  ");
        assert_eq!(feed_url(), DEFAULT_FEED_URL);
        std::env::remove_var(FEED_URL_ENV);
    }

    #[test]
    fn accepts_a_feed_saved_with_a_utf8_bom() {
        assert!(parse_feed(&format!("\u{feff}{GOOD}")).is_ok());
    }

    #[test]
    fn rejects_bad_fields() {
        let bad_hash = GOOD.replace(
            "0000000000000000000000000000000000000000000000000000000000000000",
            "abc",
        );
        assert!(parse_feed(&bad_hash).is_err());
        assert!(parse_feed(&GOOD.replace("https://", "http://")).is_err());
        assert!(parse_feed(&GOOD.replace("0.11.0", "onze")).is_err());
        assert!(parse_feed(&GOOD.replace("1234", "0")).is_err());
        assert!(parse_feed("{}").is_err());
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
}

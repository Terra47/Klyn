//! Download em fluxo com progresso e validação de tamanho e SHA-256.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::feed::{is_https, require_secure, Download, Feed};
use crate::DistError;

const CHUNK: usize = 64 * 1024;
const FEED_TIMEOUT: Duration = Duration::from_secs(5);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// Andamento do download.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub received: u64,
    pub total: u64,
    /// De 0 a 100.
    pub percent: f64,
    /// Velocidade média dos últimos instantes, em MB/s (1 MB = 1.000.000 bytes).
    pub speed_mbps: f64,
}

fn agent(url: &str, timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(is_https(url))
        .timeout_global(Some(timeout))
        .build()
        .into()
}

/// Baixa o pacote para `dest`. O arquivo só aparece em `dest` depois de conferido; durante o
/// download existe como `dest.part`. `on_progress` é chamado no máximo a cada 100 ms e ao final.
pub fn download_package(
    pkg: &Download,
    dest: &Path,
    on_progress: &mut dyn FnMut(&DownloadProgress),
) -> Result<(), DistError> {
    require_secure(&pkg.url)?;
    let response = agent(&pkg.url, Duration::from_secs(600))
        .get(&pkg.url)
        .call()
        .map_err(|e| DistError::Network(e.to_string()))?;
    let mut body = response.into_body();
    save_verified(body.as_reader(), pkg, dest, on_progress)
}

/// Baixa e valida o feed, com limite de 5 segundos e sem aceitar resposta em cache. Para de
/// ler em `max_bytes`.
pub fn fetch_feed(url: &str, max_bytes: u64) -> Result<Feed, DistError> {
    require_secure(url)?;
    let response = agent(url, FEED_TIMEOUT)
        .get(url)
        .header("Cache-Control", "no-cache")
        .header("Pragma", "no-cache")
        .call()
        .map_err(|e| DistError::Network(e.to_string()))?;
    let mut text = String::new();
    response
        .into_body()
        .into_reader()
        .take(max_bytes + 1)
        .read_to_string(&mut text)
        .map_err(|e| DistError::Network(e.to_string()))?;
    if text.len() as u64 > max_bytes {
        return Err(DistError::LimitExceeded("tamanho do feed"));
    }
    crate::feed::parse_feed(&text)
}

/// Lê `reader` até o fim, grava em `dest.part`, confere tamanho e SHA-256 e só então renomeia.
/// Para de ler se o fluxo passar do tamanho declarado, então um servidor hostil não enche o disco.
pub fn save_verified(
    mut reader: impl Read,
    pkg: &Download,
    dest: &Path,
    on_progress: &mut dyn FnMut(&DownloadProgress),
) -> Result<(), DistError> {
    let part = dest.with_extension("part");
    let result = copy_checked(&mut reader, pkg, &part, on_progress);
    match result {
        Ok(()) => fs::rename(&part, dest).map_err(|e| DistError::io(dest, e)),
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e)
        }
    }
}

fn copy_checked(
    reader: &mut impl Read,
    pkg: &Download,
    part: &Path,
    on_progress: &mut dyn FnMut(&DownloadProgress),
) -> Result<(), DistError> {
    let mut file = File::create(part).map_err(|e| DistError::io(part, e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    let mut received: u64 = 0;
    let started = Instant::now();
    let mut last_report = started;
    let mut last_bytes: u64 = 0;
    let mut speed_mbps = 0.0;
    let report = |received: u64, speed_mbps: f64| DownloadProgress {
        received,
        total: pkg.size_bytes,
        percent: (received as f64 / pkg.size_bytes as f64 * 100.0).min(100.0),
        speed_mbps,
    };
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| DistError::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        received += n as u64;
        if received > pkg.size_bytes {
            return Err(DistError::SizeMismatch {
                expected: pkg.size_bytes,
                received,
            });
        }
        let chunk = &buf[..n];
        hasher.update(chunk);
        file.write_all(chunk).map_err(|e| DistError::io(part, e))?;
        let elapsed = last_report.elapsed();
        if elapsed >= PROGRESS_INTERVAL {
            speed_mbps = (received - last_bytes) as f64 / elapsed.as_secs_f64() / 1_000_000.0;
            last_report = Instant::now();
            last_bytes = received;
            on_progress(&report(received, speed_mbps));
        }
    }
    file.flush().map_err(|e| DistError::io(part, e))?;
    if received != pkg.size_bytes {
        return Err(DistError::SizeMismatch {
            expected: pkg.size_bytes,
            received,
        });
    }
    if hex(hasher.finalize().as_slice()) != pkg.sha256.to_ascii_lowercase() {
        return Err(DistError::HashMismatch);
    }
    on_progress(&report(received, speed_mbps));
    Ok(())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg_for(data: &[u8]) -> Download {
        Download {
            url: "https://example.org/x.zip".into(),
            sha256: hex(Sha256::digest(data).as_slice()),
            size_bytes: data.len() as u64,
        }
    }

    #[test]
    fn saves_a_matching_stream_and_reports_progress() {
        let dir = tempfile::tempdir().unwrap();
        let data = vec![7u8; 200_000];
        let dest = dir.path().join("p.zip");
        let mut last = None;
        save_verified(&data[..], &pkg_for(&data), &dest, &mut |p| last = Some(*p)).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), data);
        let last = last.unwrap();
        assert_eq!((last.received, last.total), (200_000, 200_000));
        assert!((last.percent - 100.0).abs() < f64::EPSILON);
        assert!(!dir.path().join("p.part").exists());
    }

    #[test]
    fn wrong_hash_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let data = b"conteudo".to_vec();
        let mut pkg = pkg_for(&data);
        pkg.sha256 = hex(Sha256::digest(b"outro").as_slice());
        let dest = dir.path().join("p.zip");
        let err = save_verified(&data[..], &pkg, &dest, &mut |_| {}).unwrap_err();
        assert!(matches!(err, DistError::HashMismatch));
        assert!(!dest.exists() && !dir.path().join("p.part").exists());
    }

    #[test]
    fn stream_larger_or_smaller_than_declared_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let data = b"0123456789".to_vec();
        let dest = dir.path().join("p.zip");
        let mut pkg = pkg_for(&data);
        pkg.size_bytes = 5;
        assert!(matches!(
            save_verified(&data[..], &pkg, &dest, &mut |_| {}),
            Err(DistError::SizeMismatch { .. })
        ));
        pkg.size_bytes = 50;
        assert!(matches!(
            save_verified(&data[..], &pkg, &dest, &mut |_| {}),
            Err(DistError::SizeMismatch { .. })
        ));
        assert!(!dest.exists());
    }

    #[test]
    fn plain_http_is_refused_before_any_request() {
        let mut pkg = pkg_for(b"x");
        pkg.url = "http://example.org/x.zip".into();
        let dest = tempfile::tempdir().unwrap().path().join("p.zip");
        assert!(matches!(
            download_package(&pkg, &dest, &mut |_| {}),
            Err(DistError::InsecureUrl(_))
        ));
    }
}

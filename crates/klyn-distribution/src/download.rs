//! Download em fluxo com progresso e validação de tamanho e SHA-256.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::feed::{is_loopback_http, require_secure_url, Target};
use crate::DistError;

const CHUNK: usize = 64 * 1024;

/// Cliente HTTP: só HTTPS, exceto endereço local (http), que também não segue redirecionamentos.
fn build_agent(url: &str, timeout_secs: u64) -> ureq::Agent {
    let local = is_loopback_http(url);
    let mut cfg = ureq::Agent::config_builder()
        .https_only(!local)
        .timeout_global(Some(Duration::from_secs(timeout_secs)));
    if local {
        cfg = cfg.max_redirects(0);
    }
    cfg.build().into()
}

/// Baixa o pacote para `dest`. O arquivo só aparece em `dest` depois de conferido; durante o
/// download existe como `dest.part`. `on_progress` recebe (bytes recebidos, total declarado).
pub fn download_package(
    pkg: &Target,
    dest: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), DistError> {
    download_package_cancellable(pkg, dest, on_progress, &AtomicBool::new(false))
}

/// Como [`download_package`], mas para com `DistError::Cancelled` assim que `cancel` vira
/// verdadeiro. O `.part` parcial é apagado.
pub fn download_package_cancellable(
    pkg: &Target,
    dest: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<(), DistError> {
    require_secure_url(&pkg.url)?;
    let agent = build_agent(&pkg.url, 600);
    let response = agent
        .get(&pkg.url)
        .header("Cache-Control", "no-cache")
        .call()
        .map_err(|e| DistError::Network(e.to_string()))?;
    let mut body = response.into_body();
    save_verified_cancellable(body.as_reader(), pkg, dest, on_progress, cancel)
}

/// Baixa um documento de texto pequeno (o feed). Para de ler em `max_bytes`.
pub fn fetch_feed(url: &str, max_bytes: u64) -> Result<crate::feed::Feed, DistError> {
    require_secure_url(url)?;
    let agent = build_agent(url, 20);
    let response = agent
        .get(url)
        .header("Cache-Control", "no-cache")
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
    reader: impl Read,
    pkg: &Target,
    dest: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), DistError> {
    save_verified_cancellable(reader, pkg, dest, on_progress, &AtomicBool::new(false))
}

/// Como [`save_verified`], com cancelamento.
pub fn save_verified_cancellable(
    mut reader: impl Read,
    pkg: &Target,
    dest: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<(), DistError> {
    let part = dest.with_extension("part");
    let result = copy_checked(&mut reader, pkg, &part, on_progress, cancel);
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
    pkg: &Target,
    part: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
    cancel: &AtomicBool,
) -> Result<(), DistError> {
    let mut file = File::create(part).map_err(|e| DistError::io(part, e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    let mut received: u64 = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DistError::Cancelled);
        }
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
        on_progress(received, pkg.size_bytes);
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
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg_for(data: &[u8]) -> Target {
        Target {
            url: "https://example.org/x.zip".into(),
            sha256: hex(Sha256::digest(data).as_slice()),
            size_bytes: data.len() as u64,
            executable: "klyn".into(),
        }
    }

    #[test]
    fn saves_a_matching_stream_and_reports_progress() {
        let dir = tempfile::tempdir().unwrap();
        let data = vec![7u8; 200_000];
        let dest = dir.path().join("p.zip");
        let mut last = (0, 0);
        save_verified(&data[..], &pkg_for(&data), &dest, &mut |a, b| last = (a, b)).unwrap();
        assert_eq!(fs::read(&dest).unwrap(), data);
        assert_eq!(last, (200_000, 200_000));
        assert!(!dir.path().join("p.part").exists());
    }

    #[test]
    fn wrong_hash_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let data = b"conteudo".to_vec();
        let mut pkg = pkg_for(&data);
        pkg.sha256 = hex(Sha256::digest(b"outro").as_slice());
        let dest = dir.path().join("p.zip");
        let err = save_verified(&data[..], &pkg, &dest, &mut |_, _| {}).unwrap_err();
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
            save_verified(&data[..], &pkg, &dest, &mut |_, _| {}),
            Err(DistError::SizeMismatch { .. })
        ));
        pkg.size_bytes = 50;
        assert!(matches!(
            save_verified(&data[..], &pkg, &dest, &mut |_, _| {}),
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
            download_package(&pkg, &dest, &mut |_, _| {}),
            Err(DistError::InsecureUrl(_))
        ));
    }

    #[test]
    fn cancelar_apaga_o_parcial() {
        let data = vec![7u8; 200_000];
        let dest = tempfile::tempdir().unwrap().keep().join("p.zip");
        let cancel = AtomicBool::new(true);
        let err =
            save_verified_cancellable(&data[..], &pkg_for(&data), &dest, &mut |_, _| {}, &cancel)
                .unwrap_err();
        assert!(matches!(err, DistError::Cancelled));
        assert!(!dest.exists() && !dest.with_extension("part").exists());
    }
}

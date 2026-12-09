//! Fluxo completo contra um servidor HTTP local: feed, download, SHA-256, extração e estado.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use klyn_distribution::download::fetch_feed;
use klyn_distribution::install::{
    check, install_or_update, InstallEvent, InstallOptions, InstallOutcome,
};
use klyn_distribution::integrity;
use klyn_distribution::paths::Layout;
use klyn_distribution::process::{AppProcess, APP_EXECUTABLES};
use klyn_distribution::DistError;
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

struct Idle;

impl AppProcess for Idle {
    fn is_running(&self) -> bool {
        false
    }
    fn request_close(&self) {}
}

struct Server {
    port: u16,
    stop: Arc<AtomicBool>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn build_zip(exe_body: &[u8]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    let mut w = zip::ZipWriter::new(&mut buf);
    w.start_file(APP_EXECUTABLES[0], SimpleFileOptions::default())
        .unwrap();
    w.write_all(exe_body).unwrap();
    w.finish().unwrap();
    buf.into_inner()
}

fn sha_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Serve `/feed.json` (montado com a porta real) e `/pacote.zip`.
fn start(zip: Vec<u8>, feed_for_port: impl FnOnce(u16) -> String) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let feed = feed_for_port(port);
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::spawn(move || {
        while !flag.load(Ordering::Relaxed) {
            let Ok((mut conn, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            conn.set_nonblocking(false).unwrap();
            let mut req = [0u8; 4096];
            let n = conn.read(&mut req).unwrap_or(0);
            let head = String::from_utf8_lossy(&req[..n]).to_lowercase();
            let body = if head.starts_with("get /feed.json") {
                assert!(head.contains("cache-control: no-cache"), "{head}");
                feed.clone().into_bytes()
            } else {
                zip.clone()
            };
            let _ = write!(
                conn,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = conn.write_all(&body);
        }
    });
    Server { port, stop }
}

fn feed_json(port: u16, size: usize, sha: &str) -> String {
    format!(
        r#"{{"latest_version":"0.11.0","min_launcher_version":"0.1.0",
        "download":{{"url":"http://127.0.0.1:{port}/pacote.zip","sha256":"{sha}","size_bytes":{size}}}}}"#
    )
}

#[test]
fn installs_from_a_local_server_with_progress() {
    let zip = build_zip(b"programa");
    let (size, sha) = (zip.len(), sha_hex(&zip));
    let server = start(zip, |port| feed_json(port, size, &sha));
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path().join("Klyn"));

    let feed = fetch_feed(
        &format!("http://127.0.0.1:{}/feed.json", server.port),
        65_536,
    )
    .unwrap();
    assert!(check(&layout, &feed, "0.1.0").unwrap().update_available);

    let mut events = Vec::new();
    let outcome = install_or_update(
        &layout,
        &feed,
        "0.1.0",
        &Idle,
        InstallOptions::default(),
        &mut |e| events.push(e),
    )
    .unwrap();
    assert_eq!(
        outcome,
        InstallOutcome::Installed {
            version: "0.11.0".into()
        }
    );
    assert!(events
        .iter()
        .any(|e| matches!(e, InstallEvent::Progress(p) if p.percent >= 100.0)));
    assert_eq!(
        std::fs::read(layout.app().join(APP_EXECUTABLES[0])).unwrap(),
        b"programa"
    );
    assert!(integrity::verify(&layout).unwrap().ok);
    assert!(!check(&layout, &feed, "0.1.0").unwrap().update_available);

    let again = install_or_update(
        &layout,
        &feed,
        "0.1.0",
        &Idle,
        InstallOptions::default(),
        &mut |_| {},
    )
    .unwrap();
    assert!(matches!(again, InstallOutcome::AlreadyCurrent { .. }));
}

#[test]
fn wrong_hash_aborts_before_touching_app_and_cleans_temp() {
    let zip = build_zip(b"adulterado");
    let size = zip.len();
    let wrong = sha_hex(b"outra coisa");
    let server = start(zip, |port| feed_json(port, size, &wrong));
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path().join("Klyn"));
    std::fs::create_dir_all(layout.app()).unwrap();
    std::fs::write(layout.app().join("marca.txt"), b"intacto").unwrap();

    let feed = fetch_feed(
        &format!("http://127.0.0.1:{}/feed.json", server.port),
        65_536,
    )
    .unwrap();
    let err = install_or_update(
        &layout,
        &feed,
        "0.1.0",
        &Idle,
        InstallOptions::default(),
        &mut |_| {},
    )
    .unwrap_err();
    assert!(matches!(err, DistError::HashMismatch));
    assert_eq!(
        std::fs::read(layout.app().join("marca.txt")).unwrap(),
        b"intacto"
    );
    assert!(!layout.temp().exists());
}

#![allow(clippy::unwrap_used)]
//! Fluxo completo contra um servidor HTTP local: feed, download, instalação e integridade.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

use klyn_distribution::download::{download_package, fetch_feed};
use klyn_distribution::feed::resolve_feed_url;
use klyn_distribution::integrity::{self, hash_file, Integrity};
use klyn_distribution::paths::app_dir;
use klyn_distribution::state::State;
use klyn_distribution::{install, DistError};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

struct Server {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
}

fn package() -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [("klyn", &b"binario"[..]), ("lib/dados.bin", &b"dados"[..])] {
        w.start_file(name, SimpleFileOptions::default()).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn feed_json(base: &str, zip: &[u8]) -> String {
    let sha: String = Sha256::digest(zip)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let target = |exe: &str| {
        format!(
            r#"{{"url":"{base}/pacote.zip","sha256":"{sha}","size_bytes":{},"executable":"{exe}"}}"#,
            zip.len()
        )
    };
    format!(
        r#"{{"latest_version":"1.2.3","min_launcher_version":"0.1.0","targets":{{"windows-x86_64":{},"linux-x86_64":{}}}}}"#,
        target("klyn"),
        target("klyn")
    )
}

fn respond(mut stream: TcpStream, log: &Mutex<Vec<String>>, feed: &str, zip: &[u8]) {
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
    log.lock().unwrap().push(req);
    let (status, body): (&str, Vec<u8>) = match path.as_str() {
        "/feed.json" => ("200 OK", feed.as_bytes().to_vec()),
        "/pacote.zip" => ("200 OK", zip.to_vec()),
        _ => ("404 Not Found", Vec::new()),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}

fn start() -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let zip = package();
    let feed = feed_json(&base, &zip);
    let requests = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&requests);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            respond(stream, &log, &feed, &zip);
        }
    });
    Server { base, requests }
}

#[test]
fn fluxo_completo_no_servidor_local() {
    let server = start();
    let feed_url = resolve_feed_url(
        "https://exemplo.org/feed.json",
        Some(&format!("{}/feed.json", server.base)),
    );
    assert!(feed_url.starts_with("http://127.0.0.1:"));

    let feed = fetch_feed(&feed_url, 64 * 1024).unwrap();
    assert_eq!(feed.latest_version, "1.2.3");
    let target = feed.target("linux-x86_64").unwrap();

    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("pacote.zip");
    let mut last = (0, 0);
    download_package(target, &archive, &mut |r, t| last = (r, t)).unwrap();
    assert_eq!(last.0, last.1);

    let exe = install::install_app(&archive, dir.path(), &target.executable).unwrap();
    integrity::write_manifest(dir.path()).unwrap();
    let state = State {
        version: feed.latest_version.clone(),
        target: "linux-x86_64".into(),
        executable: target.executable.clone(),
        exe_sha256: Some(hash_file(&exe).unwrap()),
    };
    assert_eq!(
        integrity::verify_install(dir.path(), &state).unwrap(),
        Integrity::Intact
    );

    fs::write(app_dir(dir.path()).join("lib/dados.bin"), b"adulterado").unwrap();
    assert_eq!(
        integrity::verify_install(dir.path(), &state).unwrap(),
        Integrity::Changed
    );

    // Cada requisição pediu para não usar cache.
    let log = server.requests.lock().unwrap();
    assert!(log.len() >= 2);
    for req in log.iter() {
        assert!(
            req.to_ascii_lowercase().contains("cache-control: no-cache"),
            "sem no-cache: {req}"
        );
    }
}

#[test]
fn http_fora_da_maquina_e_recusado() {
    let err = fetch_feed("http://example.com/feed.json", 1024).unwrap_err();
    assert!(matches!(err, DistError::InsecureUrl(_)));
    assert_eq!(
        resolve_feed_url("https://a/f.json", Some("http://example.com/f.json")),
        "https://a/f.json"
    );
}

#[test]
fn pacote_adulterado_no_servidor_e_recusado() {
    let server = start();
    let feed = fetch_feed(&format!("{}/feed.json", server.base), 64 * 1024).unwrap();
    let mut target = feed.target("linux-x86_64").unwrap().clone();
    target.sha256 = "0".repeat(64);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("p.zip");
    let err = download_package(&target, &dest, &mut |_, _| {}).unwrap_err();
    assert!(matches!(err, DistError::HashMismatch));
    assert!(!Path::new(&dest).exists());
}

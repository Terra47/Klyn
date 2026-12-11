//! Procura possíveis resíduos de aplicativos (somente leitura). Cada resultado é uma suposição
//! com grau de confiança; nada daqui apaga ou move arquivos.

use crate::storage::{scan_usage, ScanProgress};
use klyn_core::residue::{app_keys, classify, Confidence};
use klyn_platform::{AppInventory, FileSystemScanner};
use std::sync::atomic::AtomicBool;

/// Pastas de dados do usuário onde procurar (variável de ambiente de cada uma).
pub const ROOTS: &[&str] = &["LOCALAPPDATA", "APPDATA"];

/// Máximo de resultados devolvidos (os maiores primeiro).
pub const MAX_RESULTS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Residue {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub age_days: Option<u64>,
    pub confidence: Confidence,
}

/// Idade em dias a partir da data de modificação; `None` se o sistema não informou ou se a
/// data está no futuro (relógio errado).
fn age_days(modified_ms: Option<u64>, now_ms: u64) -> Option<u64> {
    let m = modified_ms?;
    now_ms.checked_sub(m).map(|d| d / 86_400_000)
}

pub fn find_residues(
    scanner: &dyn FileSystemScanner,
    apps: &dyn AppInventory,
    env: &dyn Fn(&str) -> Option<String>,
    now_ms: u64,
    cancel: &AtomicBool,
) -> Result<Vec<Residue>, String> {
    let installed = apps.installed_apps().map_err(|e| e.to_string())?;
    if installed.is_empty() {
        // Sem a lista de instalados não dá para comparar: melhor não opinar do que errar.
        return Err("a lista de aplicativos instalados está vazia".to_owned());
    }
    let keys: Vec<String> = installed
        .iter()
        .flat_map(|a| {
            app_keys(
                &a.name,
                a.publisher.as_deref(),
                a.install_location.as_deref(),
            )
        })
        .collect();

    let mut out = Vec::new();
    for var in ROOTS {
        let Some(root) = env(var).filter(|v| !v.trim().is_empty()) else {
            continue;
        };
        let Ok(entries) = scanner.list_dir(&root) else {
            continue;
        };
        let base = root.trim_end_matches(['\\', '/']).to_owned();
        for e in entries {
            if !e.is_dir || e.is_link {
                continue;
            }
            let age = age_days(e.modified_ms, now_ms);
            let Some(confidence) = classify(&e.name, age, &keys) else {
                continue;
            };
            let path = klyn_core::path::join(&base, &e.name);
            let r = scan_usage(scanner, &path, cancel, &ScanProgress::default());
            out.push(Residue {
                path,
                name: e.name,
                bytes: r.root.size_bytes,
                age_days: age,
                confidence,
            });
        }
    }
    out.sort_by(|a, b| {
        b.confidence
            .cmp(&a.confidence)
            .then(b.bytes.cmp(&a.bytes))
            .then(a.name.cmp(&b.name))
    });
    out.truncate(MAX_RESULTS);
    Ok(out)
}

/// Pastas que provavelmente sobraram de um app que acabou de ser desinstalado. Só leitura.
/// `apps` deve ser o inventário atual (já sem o app removido).
pub fn find_app_residues(
    scanner: &dyn FileSystemScanner,
    apps: &dyn AppInventory,
    env: &dyn Fn(&str) -> Option<String>,
    removed_name: &str,
    removed_location: Option<&str>,
    now_ms: u64,
    cancel: &AtomicBool,
) -> Result<Vec<Residue>, String> {
    let installed = apps.installed_apps().map_err(|e| e.to_string())?;
    let remaining: Vec<String> = installed
        .iter()
        .flat_map(|a| {
            app_keys(
                &a.name,
                a.publisher.as_deref(),
                a.install_location.as_deref(),
            )
        })
        .collect();
    let removed = klyn_core::residue::removed_app_keys(removed_name, removed_location);
    if removed.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for var in ROOTS {
        let Some(root) = env(var).filter(|v| !v.trim().is_empty()) else {
            continue;
        };
        let Ok(entries) = scanner.list_dir(&root) else {
            continue;
        };
        let base = root.trim_end_matches(['\\', '/']).to_owned();
        for e in entries {
            if !e.is_dir || e.is_link {
                continue;
            }
            let Some(confidence) =
                klyn_core::residue::classify_removed(&e.name, &removed, &remaining)
            else {
                continue;
            };
            let path = klyn_core::path::join(&base, &e.name);
            let r = scan_usage(scanner, &path, cancel, &ScanProgress::default());
            out.push(Residue {
                age_days: age_days(e.modified_ms, now_ms),
                path,
                name: e.name,
                bytes: r.root.size_bytes,
                confidence,
            });
        }
    }
    out.sort_by(|a, b| {
        b.confidence
            .cmp(&a.confidence)
            .then(b.bytes.cmp(&a.bytes))
            .then(a.name.cmp(&b.name))
    });
    out.truncate(MAX_RESULTS);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_platform::model::{DirEntry, InstalledApp};
    use klyn_platform::{PlatformError, Result};
    use std::collections::HashMap;

    struct Fake(HashMap<String, Vec<DirEntry>>);
    impl FileSystemScanner for Fake {
        fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>> {
            self.0.get(path).cloned().ok_or(PlatformError::AccessDenied)
        }
    }
    struct Apps(Vec<InstalledApp>);
    impl AppInventory for Apps {
        fn installed_apps(&self) -> Result<Vec<InstalledApp>> {
            Ok(self.0.clone())
        }
    }
    fn app(name: &str) -> InstalledApp {
        InstalledApp {
            id: format!("win32:cu|{name}"),
            kind: klyn_platform::model::AppKind::Win32,
            name: name.into(),
            version: None,
            publisher: None,
            install_location: None,
            size_bytes: None,
            installed_ms: None,
        }
    }
    fn dir(n: &str, modified_ms: Option<u64>) -> DirEntry {
        DirEntry {
            name: n.into(),
            is_dir: true,
            is_link: false,
            size_bytes: None,
            modified_ms,
            hardlink_id: None,
        }
    }
    fn file(n: &str, s: u64) -> DirEntry {
        DirEntry {
            name: n.into(),
            is_dir: false,
            is_link: false,
            size_bytes: Some(s),
            modified_ms: None,
            hardlink_id: None,
        }
    }
    fn env(n: &str) -> Option<String> {
        (n == "LOCALAPPDATA").then(|| "C:\\L".to_owned())
    }
    const DAY: u64 = 86_400_000;

    #[test]
    fn lists_unmatched_folders_with_size_age_and_confidence() {
        let now = 1000 * DAY;
        let mut m = HashMap::new();
        m.insert(
            "C:\\L".into(),
            vec![
                dir("Spotify", Some(now)),
                dir("OldGameStudio", Some(now - 500 * DAY)),
                dir("NewThing", Some(now - 10 * DAY)),
                file("loose.txt", 5),
            ],
        );
        m.insert(
            "C:\\L\\OldGameStudio".into(),
            vec![file("a", 70), file("b", 30)],
        );
        m.insert("C:\\L\\NewThing".into(), vec![file("c", 999)]);
        let r = find_residues(
            &Fake(m),
            &Apps(vec![app("Spotify")]),
            &env,
            now,
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].name, "OldGameStudio");
        assert_eq!(
            (r[0].bytes, r[0].age_days, r[0].confidence),
            (100, Some(500), Confidence::Medium)
        );
        assert_eq!(r[1].name, "NewThing");
        assert_eq!(r[1].confidence, Confidence::Low);
    }

    #[test]
    fn refuses_to_guess_without_the_installed_list() {
        let r = find_residues(
            &Fake(HashMap::new()),
            &Apps(vec![]),
            &env,
            0,
            &AtomicBool::new(false),
        );
        assert!(r.is_err());
    }

    #[test]
    fn future_dates_give_no_age() {
        assert_eq!(age_days(Some(10), 5), None);
        assert_eq!(age_days(None, 5), None);
        assert_eq!(age_days(Some(0), 3 * DAY), Some(3));
    }

    #[test]
    fn app_residues_only_lists_folders_tied_to_the_removed_app() {
        let now = 1000 * DAY;
        let mut m = HashMap::new();
        m.insert(
            "C:\\L".into(),
            vec![
                dir("Spotify", Some(now - 30 * DAY)),
                dir("SpotifyCache", Some(now - 30 * DAY)),
                dir("Outro", Some(now - 900 * DAY)),
                file("loose.txt", 5),
            ],
        );
        m.insert("C:\\L\\Spotify".into(), vec![file("a", 40)]);
        m.insert("C:\\L\\SpotifyCache".into(), vec![file("b", 10)]);
        let r = find_app_residues(
            &Fake(m),
            &Apps(vec![app("Discord Client")]),
            &env,
            "Spotify",
            None,
            now,
            &AtomicBool::new(false),
        )
        .unwrap();
        let names: Vec<_> = r.iter().map(|x| (x.name.as_str(), x.confidence)).collect();
        assert_eq!(
            names,
            vec![
                ("Spotify", klyn_core::residue::Confidence::Medium),
                ("SpotifyCache", klyn_core::residue::Confidence::Low)
            ]
        );
        assert_eq!(r[0].bytes, 40);
    }
}

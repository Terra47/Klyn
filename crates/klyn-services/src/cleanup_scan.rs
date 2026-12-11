//! Mede, sem alterar nada, quanto cada categoria de limpeza documentada ocupa agora.

use crate::storage::{scan_usage, ScanProgress};
use klyn_core::cleanup::CleanupCategory;
use klyn_platform::FileSystemScanner;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryUsage {
    pub id: &'static str,
    /// Pasta medida; `None` se a variável de ambiente não existe neste sistema.
    pub path: Option<String>,
    pub bytes: u64,
    pub files: u64,
    pub needs_elevation: bool,
    /// Parte da pasta não pôde ser lida (acesso negado, links pulados): o total pode ser maior.
    pub partial: bool,
}

pub fn measure_category(
    scanner: &dyn FileSystemScanner,
    cat: &CleanupCategory,
    env: &dyn Fn(&str) -> Option<String>,
    cancel: &AtomicBool,
) -> CategoryUsage {
    let mut out = CategoryUsage {
        id: cat.id,
        path: cat.resolve(env),
        bytes: 0,
        files: 0,
        needs_elevation: cat.needs_elevation,
        partial: false,
    };
    let Some(path) = out.path.clone() else {
        return out;
    };
    match cat.only_files {
        None => {
            let report = scan_usage(scanner, &path, cancel, &ScanProgress::default());
            out.bytes = report.root.size_bytes;
            out.files = report.root.files;
            out.partial = report.root.partial || report.cancelled;
        }
        Some(filter) => match scanner.list_dir(&path) {
            Ok(entries) => {
                for e in entries {
                    if e.is_link {
                        out.partial = true;
                    } else if !e.is_dir && filter.matches(&e.name) {
                        out.bytes += e.size_bytes.unwrap_or(0);
                        out.files += 1;
                    }
                }
            }
            Err(_) => out.partial = true,
        },
    }
    out
}

/// Mede todas as categorias documentadas.
pub fn measure_all(
    scanner: &dyn FileSystemScanner,
    env: &dyn Fn(&str) -> Option<String>,
    cancel: &AtomicBool,
) -> Vec<CategoryUsage> {
    measure_all_of(klyn_core::cleanup::Os::current(), scanner, env, cancel)
}

/// Como `measure_all`, para as categorias de um sistema específico.
pub fn measure_all_of(
    os: klyn_core::cleanup::Os,
    scanner: &dyn FileSystemScanner,
    env: &dyn Fn(&str) -> Option<String>,
    cancel: &AtomicBool,
) -> Vec<CategoryUsage> {
    klyn_core::cleanup::categories_of(os)
        // Downloads é pasta pessoal: só a limpeza automática (opt-in) a usa.
        .filter(|c| c.id != klyn_core::cleanup::DOWNLOADS)
        .map(|c| (c, measure_category(scanner, c, env, cancel)))
        // Pasta de sistema de outra distribuição (apt no Fedora, pacman no Debian...): não
        // existe aqui, então não aparece. Negada ou parcial aparece, com o aviso de sempre.
        .filter(|(c, u)| present_here(scanner, c, u))
        .map(|(_, u)| u)
        .collect()
}

fn present_here(scanner: &dyn FileSystemScanner, cat: &CleanupCategory, u: &CategoryUsage) -> bool {
    if cat.os != klyn_core::cleanup::Os::Linux || !u.needs_elevation {
        return true;
    }
    let Some(p) = &u.path else { return false };
    if p.starts_with('/') {
        return !matches!(
            scanner.list_dir(p),
            Err(klyn_platform::PlatformError::Os(_))
        );
    }
    true
}

/// Um item candidato à limpeza: uma entrada direta da pasta da categoria (arquivo ou pasta inteira).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Caminho completo, que ainda passará pela política antes de qualquer plano.
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub bytes: u64,
    pub files: u64,
    pub partial: bool,
}

/// Máximo de itens devolvidos por categoria (os maiores primeiro).
pub const MAX_CANDIDATES: usize = 200;

/// Lista, para pré-visualização, os itens da categoria. Não altera nada. Links não entram.
pub fn list_candidates(
    scanner: &dyn FileSystemScanner,
    cat: &CleanupCategory,
    env: &dyn Fn(&str) -> Option<String>,
    cancel: &AtomicBool,
) -> Vec<Candidate> {
    let Some(root) = cat.resolve(env) else {
        return Vec::new();
    };
    let Ok(entries) = scanner.list_dir(&root) else {
        return Vec::new();
    };
    let base = root.trim_end_matches(['\\', '/']).to_owned();
    let mut out = Vec::new();
    for e in entries {
        if e.is_link {
            continue;
        }
        if let Some(filter) = cat.only_files {
            if e.is_dir || !filter.matches(&e.name) {
                continue;
            }
        }
        let path = klyn_core::path::join(&base, &e.name);
        if e.is_dir {
            let r = scan_usage(scanner, &path, cancel, &ScanProgress::default());
            out.push(Candidate {
                path,
                name: e.name,
                is_dir: true,
                bytes: r.root.size_bytes,
                files: r.root.files,
                partial: r.root.partial || r.cancelled,
            });
        } else {
            out.push(Candidate {
                path,
                name: e.name,
                is_dir: false,
                bytes: e.size_bytes.unwrap_or(0),
                files: 1,
                partial: false,
            });
        }
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.name.cmp(&b.name)));
    out.truncate(MAX_CANDIDATES);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use klyn_platform::model::DirEntry;
    use klyn_platform::{PlatformError, Result};
    use std::collections::HashMap;

    struct Fake(HashMap<String, Vec<DirEntry>>);
    impl FileSystemScanner for Fake {
        fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>> {
            self.0.get(path).cloned().ok_or(PlatformError::AccessDenied)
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
    fn env(name: &str) -> Option<String> {
        match name {
            "TEMP" => Some("C:\\T".into()),
            "LOCALAPPDATA" => Some("C:\\L".into()),
            _ => None,
        }
    }

    #[test]
    fn measures_a_whole_folder_category() {
        let mut m = HashMap::new();
        m.insert("C:\\T".into(), vec![file("a", 10), file("b", 5)]);
        let u = measure_all_of(
            klyn_core::cleanup::Os::Windows,
            &Fake(m),
            &env,
            &AtomicBool::new(false),
        );
        let t = u.iter().find(|c| c.id == "user_temp").unwrap();
        assert_eq!((t.bytes, t.files, t.partial), (15, 2, false));
    }

    #[test]
    fn filtered_category_counts_only_matching_files() {
        let mut m = HashMap::new();
        m.insert(
            "C:\\L\\Microsoft\\Windows\\Explorer".into(),
            vec![file("thumbcache_32.db", 7), file("iconcache_32.db", 100)],
        );
        let u = measure_all_of(
            klyn_core::cleanup::Os::Windows,
            &Fake(m),
            &env,
            &AtomicBool::new(false),
        );
        let t = u.iter().find(|c| c.id == "thumbnail_cache").unwrap();
        assert_eq!((t.bytes, t.files), (7, 1));
    }

    #[test]
    fn candidates_list_top_level_items_largest_first_without_links() {
        let mut m = HashMap::new();
        m.insert(
            "C:\\T".into(),
            vec![
                file("small", 1),
                DirEntry {
                    name: "dir".into(),
                    is_dir: true,
                    is_link: false,
                    size_bytes: None,
                    modified_ms: None,
                    hardlink_id: None,
                },
                DirEntry {
                    name: "lnk".into(),
                    is_dir: false,
                    is_link: true,
                    size_bytes: None,
                    modified_ms: None,
                    hardlink_id: None,
                },
            ],
        );
        m.insert("C:\\T\\dir".into(), vec![file("x", 50), file("y", 5)]);
        let cat = klyn_core::cleanup::category("user_temp").unwrap();
        let c = list_candidates(&Fake(m), cat, &env, &AtomicBool::new(false));
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].name.as_str(), c[0].bytes, c[0].files), ("dir", 55, 2));
        assert_eq!(c[0].path, "C:\\T\\dir");
        assert_eq!(c[1].name, "small");
    }

    #[test]
    fn candidates_respect_the_name_filter() {
        let mut m = HashMap::new();
        m.insert(
            "C:\\L\\Microsoft\\Windows\\Explorer".into(),
            vec![file("thumbcache_32.db", 7), file("other.db", 9)],
        );
        let cat = klyn_core::cleanup::category("thumbnail_cache").unwrap();
        let c = list_candidates(&Fake(m), cat, &env, &AtomicBool::new(false));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].name, "thumbcache_32.db");
    }

    #[test]
    fn unreadable_or_absent_is_reported_not_zeroed_silently() {
        let u = measure_all_of(
            klyn_core::cleanup::Os::Windows,
            &Fake(HashMap::new()),
            &env,
            &AtomicBool::new(false),
        );
        let t = u.iter().find(|c| c.id == "user_temp").unwrap();
        assert!(t.partial);
        let w = u.iter().find(|c| c.id == "windows_temp").unwrap();
        assert!(w.path.is_none() && w.needs_elevation);
    }
}

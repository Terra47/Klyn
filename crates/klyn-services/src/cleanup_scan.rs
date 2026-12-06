//! Mede, sem alterar nada, quanto cada categoria de limpeza documentada ocupa agora.

use crate::storage::{scan_usage, ScanProgress};
use klyn_core::cleanup::{CleanupCategory, CATEGORIES};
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
    CATEGORIES
        .iter()
        .map(|c| measure_category(scanner, c, env, cancel))
        .collect()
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
        let u = measure_all(&Fake(m), &env, &AtomicBool::new(false));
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
        let u = measure_all(&Fake(m), &env, &AtomicBool::new(false));
        let t = u.iter().find(|c| c.id == "thumbnail_cache").unwrap();
        assert_eq!((t.bytes, t.files), (7, 1));
    }

    #[test]
    fn unreadable_or_absent_is_reported_not_zeroed_silently() {
        let u = measure_all(&Fake(HashMap::new()), &env, &AtomicBool::new(false));
        let t = u.iter().find(|c| c.id == "user_temp").unwrap();
        assert!(t.partial);
        let w = u.iter().find(|c| c.id == "windows_temp").unwrap();
        assert!(w.path.is_none() && w.needs_elevation);
    }
}

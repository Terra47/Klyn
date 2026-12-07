//! Percurso de arquivos (somente leitura) compartilhado pela pesquisa e pela varredura.
//! Nunca segue links, conta cada hardlink uma vez, pode ser pausado e cancelado, e dá folga ao
//! disco e ao processador para não atrapalhar quem está usando o computador.

use crate::storage::ScanProgress;
use klyn_platform::model::DirEntry;
use klyn_platform::FileSystemScanner;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Pastas que nunca são percorridas (o sistema as protege e não há nada útil para a pessoa).
const SKIP_DIRS: &[&str] = &["$recycle.bin", "system volume information"];

/// Pausa e cancelamento de um percurso em andamento.
#[derive(Debug, Default)]
pub struct Control {
    pub cancel: AtomicBool,
    pub paused: AtomicBool,
}

impl Control {
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    /// Espera enquanto estiver pausado. Devolve `false` se foi cancelado.
    pub fn proceed(&self) -> bool {
        while self.paused.load(Ordering::Relaxed) && !self.is_cancelled() {
            std::thread::sleep(Duration::from_millis(100));
        }
        !self.is_cancelled()
    }
}

/// Quem recebe o que o percurso encontra.
pub trait Visitor {
    /// Um arquivo (links já filtrados). `dir` é a pasta que o contém; `size` já desconta
    /// hardlinks repetidos (0 para o segundo nome do mesmo arquivo).
    fn file(&mut self, dir: &str, entry: &DirEntry, size: u64);
    /// Uma pasta terminou de ser medida (soma de tudo o que há abaixo dela).
    fn dir_done(&mut self, _path: &str, _bytes: u64, _files: u64) {}
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WalkStats {
    pub unreadable_dirs: u64,
    pub skipped_links: u64,
    pub cancelled: bool,
}

pub fn join(parent: &str, name: &str) -> String {
    if parent.ends_with('\\') || parent.ends_with('/') {
        format!("{parent}{name}")
    } else if parent.contains('/') && !parent.contains('\\') {
        format!("{parent}/{name}")
    } else {
        format!("{parent}\\{name}")
    }
}

struct Walker<'a> {
    scanner: &'a dyn FileSystemScanner,
    ctl: &'a Control,
    progress: &'a ScanProgress,
    gentle: bool,
    seen_links: HashSet<u128>,
    stats: WalkStats,
    dirs_read: u64,
}

impl Walker<'_> {
    fn walk(&mut self, path: &str, v: &mut dyn Visitor) -> (u64, u64) {
        if !self.ctl.proceed() {
            self.stats.cancelled = true;
            return (0, 0);
        }
        self.dirs_read += 1;
        if self.gentle && self.dirs_read.is_multiple_of(32) {
            std::thread::sleep(Duration::from_millis(1));
        }
        let Ok(entries) = self.scanner.list_dir(path) else {
            self.stats.unreadable_dirs += 1;
            return (0, 0);
        };
        let (mut bytes, mut files) = (0u64, 0u64);
        let mut dirs = Vec::new();
        for e in entries {
            if e.is_link {
                self.stats.skipped_links += 1;
            } else if e.is_dir {
                if !SKIP_DIRS.contains(&e.name.to_lowercase().as_str()) {
                    dirs.push(e.name);
                }
            } else {
                let mut size = e.size_bytes.unwrap_or(0);
                if let Some(id) = e.hardlink_id {
                    if !self.seen_links.insert(id) {
                        size = 0;
                    }
                }
                self.progress.files.fetch_add(1, Ordering::Relaxed);
                self.progress.bytes.fetch_add(size, Ordering::Relaxed);
                v.file(path, &e, size);
                bytes += size;
                files += 1;
            }
        }
        for name in dirs {
            let child = join(path, &name);
            let (b, f) = self.walk(&child, v);
            bytes += b;
            files += f;
            if self.stats.cancelled {
                return (bytes, files);
            }
        }
        v.dir_done(path, bytes, files);
        (bytes, files)
    }
}

/// Percorre `root` e entrega arquivos e pastas ao `visitor`. `gentle` dá folga ao disco.
pub fn walk(
    scanner: &dyn FileSystemScanner,
    root: &str,
    ctl: &Control,
    progress: &ScanProgress,
    gentle: bool,
    visitor: &mut dyn Visitor,
) -> WalkStats {
    let mut w = Walker {
        scanner,
        ctl,
        progress,
        gentle,
        seen_links: HashSet::new(),
        stats: WalkStats::default(),
        dirs_read: 0,
    };
    w.walk(root, visitor);
    w.stats.cancelled = w.stats.cancelled || ctl.is_cancelled();
    w.stats
}

#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use klyn_platform::{PlatformError, Result};
    use std::collections::HashMap;

    pub struct Fake(pub HashMap<String, Vec<DirEntry>>);
    impl FileSystemScanner for Fake {
        fn list_dir(&self, path: &str) -> Result<Vec<DirEntry>> {
            self.0.get(path).cloned().ok_or(PlatformError::AccessDenied)
        }
    }
    pub fn file(n: &str, s: u64, m: Option<u64>) -> DirEntry {
        DirEntry {
            name: n.into(),
            is_dir: false,
            is_link: false,
            size_bytes: Some(s),
            modified_ms: m,
            hardlink_id: None,
        }
    }
    pub fn dir(n: &str) -> DirEntry {
        DirEntry {
            name: n.into(),
            is_dir: true,
            is_link: false,
            size_bytes: None,
            modified_ms: None,
            hardlink_id: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::*;
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Rec {
        files: Vec<(String, u64)>,
        dirs: Vec<(String, u64, u64)>,
    }
    impl Visitor for Rec {
        fn file(&mut self, dir: &str, e: &DirEntry, size: u64) {
            self.files.push((join(dir, &e.name), size));
        }
        fn dir_done(&mut self, path: &str, bytes: u64, files: u64) {
            self.dirs.push((path.into(), bytes, files));
        }
    }

    fn tree() -> Fake {
        let mut m = HashMap::new();
        m.insert(
            "C:\\r".to_owned(),
            vec![
                file("a", 10, None),
                dir("d"),
                dir("$Recycle.Bin"),
                dir("locked"),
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
        m.insert("C:\\r\\d".into(), vec![file("b", 100, None)]);
        Fake(m)
    }

    #[test]
    fn visits_files_sums_folders_and_skips_links_recycle_bin_and_unreadable() {
        let mut rec = Rec::default();
        let s = walk(
            &tree(),
            "C:\\r",
            &Control::default(),
            &ScanProgress::default(),
            false,
            &mut rec,
        );
        assert_eq!(rec.files.len(), 2);
        assert!(rec.dirs.contains(&("C:\\r\\d".into(), 100, 1)));
        assert!(rec.dirs.contains(&("C:\\r".into(), 110, 2)));
        assert_eq!(s.unreadable_dirs, 1);
        assert_eq!(s.skipped_links, 1);
        assert!(!s.cancelled);
    }

    #[test]
    fn cancelled_walk_reports_it_and_visits_nothing() {
        let ctl = Control::default();
        ctl.cancel.store(true, Ordering::Relaxed);
        let mut rec = Rec::default();
        let s = walk(
            &tree(),
            "C:\\r",
            &ctl,
            &ScanProgress::default(),
            false,
            &mut rec,
        );
        assert!(s.cancelled);
        assert!(rec.files.is_empty());
    }

    #[test]
    fn a_hardlink_is_counted_once() {
        let mut m = HashMap::new();
        let mut a = file("a", 50, None);
        a.hardlink_id = Some(7);
        let mut b = file("b", 50, None);
        b.hardlink_id = Some(7);
        m.insert("C:\\r".to_owned(), vec![a, b]);
        let mut rec = Rec::default();
        walk(
            &Fake(m),
            "C:\\r",
            &Control::default(),
            &ScanProgress::default(),
            false,
            &mut rec,
        );
        assert_eq!(rec.dirs, vec![("C:\\r".into(), 50, 2)]);
    }
}

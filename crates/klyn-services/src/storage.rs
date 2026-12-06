//! Análise de espaço ocupado (somente leitura): mede pastas e arquivos pela porta
//! `FileSystemScanner`, sem seguir links e sem abrir arquivos. Cancelável e com progresso.

use klyn_platform::model::DirEntry;
use klyn_platform::FileSystemScanner;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

/// Quantos filhos cada pasta guarda na árvore devolvida (os maiores); o resto vira `others`.
pub const KEEP_CHILDREN: usize = 50;
/// Profundidade máxima guardada na árvore. Abaixo disso o tamanho entra na soma, sem detalhe.
pub const KEEP_DEPTH: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageNode {
    pub name: String,
    pub is_dir: bool,
    /// Soma dos arquivos abaixo (ou o tamanho do arquivo).
    pub size_bytes: u64,
    pub files: u64,
    /// Maiores filhos, do maior para o menor.
    pub children: Vec<UsageNode>,
    /// Bytes dos filhos que não couberam em `children`.
    pub others_bytes: u64,
    /// Verdadeiro se alguma parte não pôde ser lida (acesso negado, erro) ou foi pulada (link).
    pub partial: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageReport {
    pub root: UsageNode,
    pub cancelled: bool,
    pub skipped_links: u64,
    pub unreadable_dirs: u64,
}

/// Progresso compartilhado: pode ser lido por outra thread enquanto a varredura roda.
#[derive(Debug, Default)]
pub struct ScanProgress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
}

struct Ctx<'a> {
    scanner: &'a dyn FileSystemScanner,
    cancel: &'a AtomicBool,
    progress: &'a ScanProgress,
    skipped_links: AtomicU64,
    unreadable_dirs: AtomicU64,
    seen_links: Mutex<HashSet<u128>>,
}

/// Até quantas pastas da raiz são medidas ao mesmo tempo.
const MAX_WORKERS: usize = 4;

fn join(parent: &str, name: &str) -> String {
    if parent.ends_with('\\') || parent.ends_with('/') {
        format!("{parent}{name}")
    } else if parent.contains('/') && !parent.contains('\\') {
        format!("{parent}/{name}")
    } else {
        format!("{parent}\\{name}")
    }
}

fn scan_dir(ctx: &Ctx<'_>, path: &str, name: &str, depth: usize) -> UsageNode {
    let mut node = UsageNode {
        name: name.to_owned(),
        is_dir: true,
        size_bytes: 0,
        files: 0,
        children: Vec::new(),
        others_bytes: 0,
        partial: false,
    };
    if ctx.cancel.load(Ordering::Relaxed) {
        node.partial = true;
        return node;
    }
    let entries: Vec<DirEntry> = match ctx.scanner.list_dir(path) {
        Ok(e) => e,
        Err(_) => {
            ctx.unreadable_dirs.fetch_add(1, Ordering::Relaxed);
            node.partial = true;
            return node;
        }
    };
    let mut kids: Vec<UsageNode> = Vec::new();
    let mut dirs: Vec<(String, String)> = Vec::new();
    for e in entries {
        if e.is_link {
            ctx.skipped_links.fetch_add(1, Ordering::Relaxed);
            node.partial = true;
            continue;
        }
        if e.is_dir {
            dirs.push((join(path, &e.name), e.name));
            continue;
        }
        let mut size = e.size_bytes.unwrap_or(0);
        // Hardlink já contado em outro lugar: ocupa o mesmo espaço, não conta de novo.
        if let Some(id) = e.hardlink_id {
            if !ctx.seen_links.lock().is_ok_and(|mut g| g.insert(id)) {
                size = 0;
            }
        }
        ctx.progress.files.fetch_add(1, Ordering::Relaxed);
        ctx.progress.bytes.fetch_add(size, Ordering::Relaxed);
        kids.push(UsageNode {
            name: e.name,
            is_dir: false,
            size_bytes: size,
            files: 1,
            children: Vec::new(),
            others_bytes: 0,
            partial: false,
        });
    }
    // Só a raiz é paralela: as pastas de primeiro nível são medidas por alguns trabalhadores.
    if depth == 0 && dirs.len() > 1 {
        let results: Vec<Mutex<Option<UsageNode>>> =
            dirs.iter().map(|_| Mutex::new(None)).collect();
        let next = AtomicUsize::new(0);
        let workers = std::thread::available_parallelism()
            .map_or(2, std::num::NonZero::get)
            .clamp(2, MAX_WORKERS)
            .min(dirs.len());
        std::thread::scope(|sc| {
            for _ in 0..workers {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((p, n)) = dirs.get(i) else { break };
                    let child = scan_dir(ctx, p, n, depth + 1);
                    if let Ok(mut slot) = results[i].lock() {
                        *slot = Some(child);
                    }
                });
            }
        });
        for slot in results {
            if let Some(child) = slot.into_inner().ok().flatten() {
                node.size_bytes += child.size_bytes;
                node.files += child.files;
                node.partial |= child.partial;
                kids.push(child);
            }
        }
    } else {
        for (p, n) in &dirs {
            let child = scan_dir(ctx, p, n, depth + 1);
            node.size_bytes += child.size_bytes;
            node.files += child.files;
            node.partial |= child.partial;
            kids.push(child);
        }
    }
    for k in kids.iter().filter(|k| !k.is_dir) {
        node.size_bytes += k.size_bytes;
        node.files += k.files;
    }
    if depth >= KEEP_DEPTH {
        node.others_bytes = node.size_bytes;
        return node;
    }
    kids.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes).then(a.name.cmp(&b.name)));
    if kids.len() > KEEP_CHILDREN {
        node.others_bytes = kids[KEEP_CHILDREN..].iter().map(|k| k.size_bytes).sum();
        kids.truncate(KEEP_CHILDREN);
    }
    node.children = kids;
    node
}

/// Mede `root` (caminho absoluto). Se `cancel` for ativado, devolve o que foi medido até ali,
/// marcado como parcial.
pub fn scan_usage(
    scanner: &dyn FileSystemScanner,
    root: &str,
    cancel: &AtomicBool,
    progress: &ScanProgress,
) -> UsageReport {
    let ctx = Ctx {
        scanner,
        cancel,
        progress,
        skipped_links: AtomicU64::new(0),
        unreadable_dirs: AtomicU64::new(0),
        seen_links: Mutex::new(HashSet::new()),
    };
    let node = scan_dir(&ctx, root, root, 0);
    UsageReport {
        root: node,
        cancelled: cancel.load(Ordering::Relaxed),
        skipped_links: ctx.skipped_links.load(Ordering::Relaxed),
        unreadable_dirs: ctx.unreadable_dirs.load(Ordering::Relaxed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn dir(n: &str) -> DirEntry {
        DirEntry {
            name: n.into(),
            is_dir: true,
            is_link: false,
            size_bytes: None,
            modified_ms: None,
            hardlink_id: None,
        }
    }
    fn tree() -> Fake {
        let mut m = HashMap::new();
        m.insert(
            "C:\\r".into(),
            vec![
                file("a", 10),
                dir("d"),
                dir("secret"),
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
        m.insert("C:\\r\\d".into(), vec![file("b", 100), file("c", 5)]);
        Fake(m)
    }

    #[test]
    fn sums_sizes_and_sorts_largest_first() {
        let p = ScanProgress::default();
        let r = scan_usage(&tree(), "C:\\r", &AtomicBool::new(false), &p);
        assert_eq!(r.root.size_bytes, 115);
        assert_eq!(r.root.files, 3);
        assert_eq!(r.root.children[0].name, "d");
        assert_eq!(p.files.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn unreadable_and_links_are_reported_not_hidden() {
        let r = scan_usage(
            &tree(),
            "C:\\r",
            &AtomicBool::new(false),
            &ScanProgress::default(),
        );
        assert!(r.root.partial);
        assert_eq!(r.unreadable_dirs, 1);
        assert_eq!(r.skipped_links, 1);
    }

    #[test]
    fn hardlinks_are_counted_once() {
        let mut m = HashMap::new();
        let mut a = file("a", 100);
        a.hardlink_id = Some(7);
        let mut b = file("b", 100);
        b.hardlink_id = Some(7);
        m.insert("C:\\r".into(), vec![a, b, file("c", 5)]);
        let p = ScanProgress::default();
        let r = scan_usage(&Fake(m), "C:\\r", &AtomicBool::new(false), &p);
        assert_eq!(r.root.size_bytes, 105);
        assert_eq!(r.root.files, 3);
    }

    #[test]
    fn root_folders_are_measured_in_parallel_with_same_totals() {
        let mut m = HashMap::new();
        let mut root = Vec::new();
        for i in 0..8u64 {
            let d = format!("d{i}");
            root.push(dir(&d));
            m.insert(format!("C:\\r\\{d}"), vec![file("x", 10 + i), file("y", 1)]);
        }
        root.push(file("top", 1000));
        m.insert("C:\\r".into(), root);
        let p = ScanProgress::default();
        let r = scan_usage(&Fake(m), "C:\\r", &AtomicBool::new(false), &p);
        assert_eq!(
            r.root.size_bytes,
            1000 + (0..8).map(|i| 11 + i).sum::<u64>()
        );
        assert_eq!(r.root.files, 17);
        assert_eq!(r.root.children[0].name, "top");
    }

    #[test]
    fn cancel_returns_partial_result() {
        let r = scan_usage(
            &tree(),
            "C:\\r",
            &AtomicBool::new(true),
            &ScanProgress::default(),
        );
        assert!(r.cancelled && r.root.partial);
        assert_eq!(r.root.size_bytes, 0);
    }

    #[test]
    fn keeps_only_the_largest_children() {
        let mut m = HashMap::new();
        let files: Vec<_> = (0..60).map(|i| file(&format!("f{i}"), i + 1)).collect();
        m.insert("C:\\x".into(), files);
        let r = scan_usage(
            &Fake(m),
            "C:\\x",
            &AtomicBool::new(false),
            &ScanProgress::default(),
        );
        assert_eq!(r.root.children.len(), KEEP_CHILDREN);
        assert_eq!(r.root.others_bytes, (1..=10).sum::<u64>());
        assert_eq!(r.root.size_bytes, (1..=60).sum::<u64>());
    }
}

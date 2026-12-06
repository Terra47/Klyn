//! Análise de espaço ocupado (somente leitura): mede pastas e arquivos pela porta
//! `FileSystemScanner`, sem seguir links e sem abrir arquivos. Cancelável e com progresso.

use klyn_platform::model::DirEntry;
use klyn_platform::FileSystemScanner;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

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
    skipped_links: u64,
    unreadable_dirs: u64,
    seen_links: HashSet<u128>,
}

fn join(parent: &str, name: &str) -> String {
    if parent.ends_with('\\') || parent.ends_with('/') {
        format!("{parent}{name}")
    } else if parent.contains('/') && !parent.contains('\\') {
        format!("{parent}/{name}")
    } else {
        format!("{parent}\\{name}")
    }
}

fn scan_dir(ctx: &mut Ctx<'_>, path: &str, name: &str, depth: usize) -> UsageNode {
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
            ctx.unreadable_dirs += 1;
            node.partial = true;
            return node;
        }
    };
    let mut kids: Vec<UsageNode> = Vec::new();
    for e in entries {
        if e.is_link {
            ctx.skipped_links += 1;
            node.partial = true;
            continue;
        }
        let child = if e.is_dir {
            scan_dir(ctx, &join(path, &e.name), &e.name, depth + 1)
        } else {
            let mut size = e.size_bytes.unwrap_or(0);
            // Hardlink já contado em outro lugar: ocupa o mesmo espaço, não conta de novo.
            if let Some(id) = e.hardlink_id {
                if !ctx.seen_links.insert(id) {
                    size = 0;
                }
            }
            ctx.progress.files.fetch_add(1, Ordering::Relaxed);
            ctx.progress.bytes.fetch_add(size, Ordering::Relaxed);
            UsageNode {
                name: e.name,
                is_dir: false,
                size_bytes: size,
                files: 1,
                children: Vec::new(),
                others_bytes: 0,
                partial: false,
            }
        };
        node.size_bytes += child.size_bytes;
        node.files += child.files;
        node.partial |= child.partial;
        kids.push(child);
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
    let mut ctx = Ctx {
        scanner,
        cancel,
        progress,
        skipped_links: 0,
        unreadable_dirs: 0,
        seen_links: HashSet::new(),
    };
    let node = scan_dir(&mut ctx, root, root, 0);
    UsageReport {
        root: node,
        cancelled: cancel.load(Ordering::Relaxed),
        skipped_links: ctx.skipped_links,
        unreadable_dirs: ctx.unreadable_dirs,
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

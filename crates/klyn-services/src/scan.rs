//! Varredura (somente leitura): percorre as pastas pedidas e levanta o que mais ocupa espaço,
//! o que não é mexido há muito tempo e, se pedido, arquivos duplicados (conteúdo idêntico).
//! Nada é apagado aqui: o resultado alimenta sugestões que a pessoa revisa e confirma.

use crate::search::{kind_of, FileKind};
use crate::storage::ScanProgress;
use crate::walk::{join, walk, Control, Visitor};
use klyn_core::hash::Sha256;
use klyn_platform::model::DirEntry;
use klyn_platform::{FileOpener, FileSystemScanner};
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::time::Duration;

pub const KEEP_FILES: usize = 100;
pub const KEEP_FOLDERS: usize = 50;
pub const KEEP_DUPLICATE_SETS: usize = 100;
/// Arquivos menores que isto não entram na busca de duplicados (o ganho não compensa a leitura).
pub const MIN_DUPLICATE_BYTES: u64 = 1024 * 1024;
/// "Antigo e grande": não mexido há mais que o prazo e com pelo menos este tamanho.
pub const MIN_OLD_BYTES: u64 = 50 * 1024 * 1024;
/// Quantos grupos de mesmo tamanho são comparados no máximo (os maiores primeiro).
const MAX_SIZE_GROUPS: usize = 3000;
const HEAD_BYTES: u64 = 64 * 1024;
const CHUNK: usize = 256 * 1024;

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub roots: Vec<String>,
    pub duplicates: bool,
    /// Arquivos modificados antes deste instante (ms desde 1970) contam como antigos.
    pub old_before_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Walking = 0,
    Hashing = 1,
    Done = 2,
}

/// O que o andamento informa além de arquivos e bytes (compartilhado com a interface).
#[derive(Debug, Default)]
pub struct ScanStatus {
    phase: AtomicU8,
    pub hashed_files: AtomicU64,
    pub groups_total: AtomicU64,
}

impl ScanStatus {
    pub fn phase(&self) -> Phase {
        match self.phase.load(Ordering::Relaxed) {
            0 => Phase::Walking,
            1 => Phase::Hashing,
            _ => Phase::Done,
        }
    }
    fn set(&self, p: Phase) {
        self.phase.store(p as u8, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSize {
    pub path: String,
    pub bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindTotal {
    pub kind: FileKind,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigFile {
    pub path: String,
    pub size_bytes: u64,
    pub modified_ms: Option<u64>,
    pub kind: FileKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateSet {
    pub size_bytes: u64,
    /// Cópias de conteúdo idêntico (pelo menos duas), a mais antiga primeiro.
    pub copies: Vec<(String, Option<u64>)>,
}

impl DuplicateSet {
    /// Espaço que sobraria se só uma cópia ficasse.
    pub fn wasted(&self) -> u64 {
        self.size_bytes * (self.copies.len() as u64).saturating_sub(1)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanReport {
    pub roots: Vec<String>,
    pub files: u64,
    pub bytes: u64,
    pub by_kind: Vec<KindTotal>,
    pub big_files: Vec<BigFile>,
    pub big_folders: Vec<FolderSize>,
    /// Pastas logo abaixo de cada raiz, com o tamanho total (todas, em ordem decrescente).
    pub top_folders: Vec<FolderSize>,
    pub old_files: Vec<BigFile>,
    pub duplicates: Vec<DuplicateSet>,
    pub unreadable_dirs: u64,
    pub skipped_links: u64,
    pub cancelled: bool,
}

type Copies = Vec<(String, Option<u64>)>;

struct Collector {
    old_before_ms: u64,
    want_dups: bool,
    files: u64,
    bytes: u64,
    kinds: HashMap<&'static str, (FileKind, u64, u64)>,
    big: Vec<BigFile>,
    old: Vec<BigFile>,
    folders: Vec<FolderSize>,
    top: Vec<FolderSize>,
    by_size: HashMap<u64, Copies>,
    /// Maior pasta filha já terminada, por profundidade (percurso em pós-ordem).
    child_max: HashMap<usize, u64>,
    roots: Vec<String>,
}

fn depth_of(path: &str) -> usize {
    path.split(['\\', '/']).filter(|p| !p.is_empty()).count()
}

fn trim_files(v: &mut Vec<BigFile>) {
    v.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes).then(a.path.cmp(&b.path)));
    v.truncate(KEEP_FILES);
}

impl Visitor for Collector {
    fn file(&mut self, dir: &str, e: &DirEntry, size: u64) {
        self.files += 1;
        self.bytes += size;
        let kind = kind_of(&e.name);
        let k = self.kinds.entry(kind.code()).or_insert((kind, 0, 0));
        k.1 += 1;
        k.2 += size;
        if size == 0 {
            return;
        }
        let item = || BigFile {
            path: join(dir, &e.name),
            size_bytes: size,
            modified_ms: e.modified_ms,
            kind,
        };
        self.big.push(item());
        if self.big.len() >= KEEP_FILES * 4 {
            trim_files(&mut self.big);
        }
        if size >= MIN_OLD_BYTES && e.modified_ms.is_some_and(|m| m < self.old_before_ms) {
            self.old.push(item());
            if self.old.len() >= KEEP_FILES * 4 {
                trim_files(&mut self.old);
            }
        }
        if self.want_dups && size >= MIN_DUPLICATE_BYTES {
            self.by_size
                .entry(size)
                .or_default()
                .push((join(dir, &e.name), e.modified_ms));
        }
    }

    fn dir_done(&mut self, path: &str, bytes: u64, files: u64) {
        let depth = depth_of(path);
        let biggest_child = self.child_max.remove(&(depth + 1)).unwrap_or(0);
        let entry = self.child_max.entry(depth).or_insert(0);
        *entry = (*entry).max(bytes);
        let is_root = self.roots.iter().any(|r| r.eq_ignore_ascii_case(path));
        if self.is_top_level(path) {
            self.top.push(FolderSize {
                path: path.to_owned(),
                bytes,
                files,
            });
        }
        // Só pastas onde o espaço realmente se espalha: se uma subpasta tem 80% ou mais, é ela
        // que interessa, não a pasta de cima. A raiz escolhida nunca entra.
        if !is_root && bytes > 0 && biggest_child.saturating_mul(10) < bytes.saturating_mul(8) {
            self.folders.push(FolderSize {
                path: path.to_owned(),
                bytes,
                files,
            });
            if self.folders.len() >= KEEP_FOLDERS * 8 {
                self.trim_folders();
            }
        }
    }
}

impl Collector {
    /// A pasta está logo abaixo de uma das raízes varridas?
    fn is_top_level(&self, path: &str) -> bool {
        let trim = |s: &str| s.trim_end_matches(['\\', '/']).to_owned();
        let Some((parent, _)) = path.trim_end_matches(['\\', '/']).rsplit_once(['\\', '/']) else {
            return false;
        };
        let parent = trim(parent);
        self.roots
            .iter()
            .any(|r| trim(r).eq_ignore_ascii_case(&parent))
    }

    fn trim_folders(&mut self) {
        self.folders
            .sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.path.cmp(&b.path)));
        self.folders.truncate(KEEP_FOLDERS);
    }
}

/// Lê até `limit` bytes (ou tudo) e devolve o SHA-256; `None` se falhou ou foi cancelado.
fn hash_file(
    opener: &dyn FileOpener,
    path: &str,
    limit: Option<u64>,
    ctl: &Control,
    gentle: bool,
) -> Option<[u8; 32]> {
    let mut r = opener.open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    let mut left = limit.unwrap_or(u64::MAX);
    while left > 0 {
        if !ctl.proceed() {
            return None;
        }
        let want = usize::try_from(left).map_or(CHUNK, |l| l.min(CHUNK));
        let n = r.read(&mut buf[..want]).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        left -= n as u64;
        if gentle {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Some(h.finish())
}

fn find_duplicates(
    opener: &dyn FileOpener,
    by_size: HashMap<u64, Copies>,
    ctl: &Control,
    status: &ScanStatus,
) -> Vec<DuplicateSet> {
    let mut groups: Vec<(u64, Copies)> =
        by_size.into_iter().filter(|(_, v)| v.len() >= 2).collect();
    groups.sort_by(|a, b| {
        (b.0 * b.1.len() as u64)
            .cmp(&(a.0 * a.1.len() as u64))
            .then(a.0.cmp(&b.0))
    });
    groups.truncate(MAX_SIZE_GROUPS);
    status
        .groups_total
        .store(groups.len() as u64, Ordering::Relaxed);
    let mut out = Vec::new();
    for (size, files) in groups {
        if ctl.is_cancelled() {
            break;
        }
        // 1) começo do arquivo; 2) arquivo inteiro só para quem coincidiu no começo.
        let mut by_head: HashMap<[u8; 32], Vec<(String, Option<u64>)>> = HashMap::new();
        for f in files {
            if let Some(h) = hash_file(opener, &f.0, Some(HEAD_BYTES), ctl, true) {
                by_head.entry(h).or_default().push(f);
            }
        }
        for same_head in by_head.into_values().filter(|v| v.len() >= 2) {
            let mut by_full: HashMap<[u8; 32], Vec<(String, Option<u64>)>> = HashMap::new();
            for f in same_head {
                if let Some(h) = hash_file(opener, &f.0, None, ctl, true) {
                    by_full.entry(h).or_default().push(f);
                }
            }
            for mut copies in by_full.into_values().filter(|v| v.len() >= 2) {
                copies.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
                out.push(DuplicateSet {
                    size_bytes: size,
                    copies,
                });
            }
        }
        status.hashed_files.fetch_add(1, Ordering::Relaxed);
    }
    out.sort_by(|a, b| {
        b.wasted()
            .cmp(&a.wasted())
            .then(a.copies[0].0.cmp(&b.copies[0].0))
    });
    out.truncate(KEEP_DUPLICATE_SETS);
    out
}

pub fn scan(
    scanner: &dyn FileSystemScanner,
    opener: &dyn FileOpener,
    opts: &ScanOptions,
    ctl: &Control,
    progress: &ScanProgress,
    status: &ScanStatus,
) -> ScanReport {
    status.set(Phase::Walking);
    let mut c = Collector {
        old_before_ms: opts.old_before_ms,
        want_dups: opts.duplicates,
        files: 0,
        bytes: 0,
        kinds: HashMap::new(),
        big: Vec::new(),
        old: Vec::new(),
        folders: Vec::new(),
        top: Vec::new(),
        by_size: HashMap::new(),
        child_max: HashMap::new(),
        roots: opts.roots.clone(),
    };
    let (mut unreadable, mut links, mut cancelled) = (0, 0, false);
    for root in &opts.roots {
        let s = walk(scanner, root, ctl, progress, true, &mut c);
        unreadable += s.unreadable_dirs;
        links += s.skipped_links;
        cancelled |= s.cancelled;
        if cancelled {
            break;
        }
    }
    let duplicates = if opts.duplicates && !cancelled {
        status.set(Phase::Hashing);
        find_duplicates(opener, std::mem::take(&mut c.by_size), ctl, status)
    } else {
        Vec::new()
    };
    cancelled |= ctl.is_cancelled();
    status.set(Phase::Done);
    trim_files(&mut c.big);
    trim_files(&mut c.old);
    c.trim_folders();
    c.top
        .sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.path.cmp(&b.path)));
    c.top.truncate(KEEP_FOLDERS);
    let mut by_kind: Vec<KindTotal> = c
        .kinds
        .into_values()
        .map(|(kind, files, bytes)| KindTotal { kind, files, bytes })
        .collect();
    by_kind.sort_by_key(|k| std::cmp::Reverse(k.bytes));
    ScanReport {
        roots: opts.roots.clone(),
        files: c.files,
        bytes: c.bytes,
        by_kind,
        big_files: c.big,
        big_folders: c.folders,
        top_folders: c.top,
        old_files: c.old,
        duplicates,
        unreadable_dirs: unreadable,
        skipped_links: links,
        cancelled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::fake::{dir, file, Fake};
    use klyn_platform::{PlatformError, Result};
    use std::io::Cursor;

    struct Mem(HashMap<String, Vec<u8>>);
    impl FileOpener for Mem {
        fn open(&self, path: &str) -> Result<Box<dyn Read + Send>> {
            self.0
                .get(path)
                .map(|b| Box::new(Cursor::new(b.clone())) as Box<dyn Read + Send>)
                .ok_or(PlatformError::AccessDenied)
        }
    }

    const MB: u64 = 1024 * 1024;

    fn fs() -> (Fake, Mem) {
        let mut m = HashMap::new();
        m.insert(
            "C:\\r".to_owned(),
            vec![
                dir("a"),
                dir("b"),
                file("solo.zip", 2 * MB, Some(10)),
                file("velho.iso", 60 * MB, Some(10)),
            ],
        );
        m.insert(
            "C:\\r\\a".into(),
            vec![
                file("x.mp4", 2 * MB, Some(100)),
                file("y.bin", 2 * MB, Some(100)),
            ],
        );
        m.insert(
            "C:\\r\\b".into(),
            vec![file("x copia.mp4", 2 * MB, Some(50))],
        );
        let mut data = HashMap::new();
        let same = vec![7u8; (2 * MB) as usize];
        let mut diff_tail = same.clone();
        *diff_tail.last_mut().unwrap() = 9; // igual no começo, diferente no fim
        data.insert("C:\\r\\a\\x.mp4".to_owned(), same.clone());
        data.insert("C:\\r\\b\\x copia.mp4".to_owned(), same);
        data.insert("C:\\r\\a\\y.bin".to_owned(), diff_tail);
        data.insert("C:\\r\\solo.zip".to_owned(), vec![1u8; (2 * MB) as usize]);
        (Fake(m), Mem(data))
    }

    fn run(dups: bool) -> ScanReport {
        let (f, o) = fs();
        scan(
            &f,
            &o,
            &ScanOptions {
                roots: vec!["C:\\r".into()],
                duplicates: dups,
                old_before_ms: 1000,
            },
            &Control::default(),
            &ScanProgress::default(),
            &ScanStatus::default(),
        )
    }

    #[test]
    fn reports_totals_kinds_big_and_old_files() {
        let r = run(false);
        assert_eq!(r.files, 5);
        assert_eq!(r.bytes, 68 * MB);
        assert_eq!(r.big_files[0].path, "C:\\r\\velho.iso");
        assert_eq!(r.old_files.len(), 1);
        assert_eq!(r.old_files[0].kind, FileKind::DiskImage);
        assert_eq!(r.by_kind[0].kind, FileKind::DiskImage);
        assert!(r.duplicates.is_empty());
    }

    #[test]
    fn finds_only_files_with_identical_content() {
        let r = run(true);
        assert_eq!(r.duplicates.len(), 1);
        let d = &r.duplicates[0];
        assert_eq!(d.wasted(), 2 * MB);
        // a mais antiga primeiro
        assert_eq!(d.copies[0].0, "C:\\r\\b\\x copia.mp4");
        assert_eq!(d.copies[1].0, "C:\\r\\a\\x.mp4");
    }

    #[test]
    fn folders_list_skips_the_root_and_parents_dominated_by_one_child() {
        let r = run(false);
        let paths: Vec<&str> = r.big_folders.iter().map(|f| f.path.as_str()).collect();
        assert!(paths.contains(&"C:\\r\\a"));
        assert!(!paths.contains(&"C:\\r"));
    }

    #[test]
    fn top_folders_are_the_direct_children_of_the_root_with_their_total() {
        let r = run(false);
        let paths: Vec<&str> = r.top_folders.iter().map(|f| f.path.as_str()).collect();
        assert!(paths.contains(&"C:\\r\\a"));
        assert!(paths.contains(&"C:\\r\\b"));
        // nada fora do primeiro nível e a própria raiz não entra
        assert!(paths.iter().all(|p| p.matches('\\').count() == 2));
        let sum: u64 = r.top_folders.iter().map(|f| f.bytes).sum();
        assert!(sum <= r.bytes);
        // em ordem decrescente
        assert!(r.top_folders.windows(2).all(|w| w[0].bytes >= w[1].bytes));
    }

    #[test]
    fn unreadable_files_are_not_reported_as_duplicates() {
        let (f, mut o) = fs();
        o.0.remove("C:\\r\\b\\x copia.mp4");
        let r = scan(
            &f,
            &o,
            &ScanOptions {
                roots: vec!["C:\\r".into()],
                duplicates: true,
                old_before_ms: 0,
            },
            &Control::default(),
            &ScanProgress::default(),
            &ScanStatus::default(),
        );
        assert!(r.duplicates.is_empty());
    }
}

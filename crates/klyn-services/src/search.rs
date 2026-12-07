//! Pesquisa de arquivos (somente leitura): por nome, tipo, tamanho, idade e pasta. Devolve os
//! maiores resultados primeiro. Apagar o que foi achado é outro passo, com pré-visualização.

use crate::storage::ScanProgress;
use crate::walk::{join, walk, Control, Visitor};
use klyn_platform::model::DirEntry;
use klyn_platform::FileSystemScanner;

/// Quantos resultados no máximo. O resto vira `truncated`.
pub const MAX_HITS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Installer,
    DiskImage,
    Log,
    Other,
}

impl FileKind {
    pub const ALL: [Self; 9] = [
        Self::Image,
        Self::Video,
        Self::Audio,
        Self::Document,
        Self::Archive,
        Self::Installer,
        Self::DiskImage,
        Self::Log,
        Self::Other,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Document => "document",
            Self::Archive => "archive",
            Self::Installer => "installer",
            Self::DiskImage => "diskImage",
            Self::Log => "log",
            Self::Other => "other",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }
}

/// Tipo do arquivo pela extensão (a única informação barata; o conteúdo não é aberto).
pub fn kind_of(name: &str) -> FileKind {
    let Some((_, ext)) = name.rsplit_once('.') else {
        return FileKind::Other;
    };
    match ext.to_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "heic" | "tif" | "tiff" | "raw"
        | "psd" | "svg" => FileKind::Image,
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" => FileKind::Video,
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" => FileKind::Audio,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "odt" | "ods"
        | "csv" | "rtf" => FileKind::Document,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" => FileKind::Archive,
        "exe" | "msi" | "msix" | "appx" => FileKind::Installer,
        "iso" | "img" | "vhd" | "vhdx" | "vmdk" => FileKind::DiskImage,
        "log" | "dmp" | "etl" => FileKind::Log,
        _ => FileKind::Other,
    }
}

#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    /// Pastas onde procurar (caminhos absolutos).
    pub roots: Vec<String>,
    /// Trecho do nome, sem diferenciar maiúsculas de minúsculas.
    pub name: Option<String>,
    /// Vazio = qualquer tipo.
    pub kinds: Vec<FileKind>,
    pub min_size: u64,
    /// Só arquivos modificados antes deste instante (ms desde 1970). Arquivo sem data não entra.
    pub modified_before_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub path: String,
    pub size_bytes: u64,
    pub modified_ms: Option<u64>,
    pub kind: FileKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchOutcome {
    pub hits: Vec<Hit>,
    /// Havia mais do que `MAX_HITS`; só os maiores foram guardados.
    pub truncated: bool,
    pub matched: u64,
    pub unreadable_dirs: u64,
    pub cancelled: bool,
}

struct Collector<'a> {
    q: &'a SearchQuery,
    needle: Option<String>,
    hits: Vec<Hit>,
    matched: u64,
}

impl Visitor for Collector<'_> {
    fn file(&mut self, dir: &str, e: &DirEntry, size: u64) {
        let size = e.size_bytes.unwrap_or(size);
        if size < self.q.min_size {
            return;
        }
        if let Some(n) = &self.needle {
            if !e.name.to_lowercase().contains(n) {
                return;
            }
        }
        let kind = kind_of(&e.name);
        if !self.q.kinds.is_empty() && !self.q.kinds.contains(&kind) {
            return;
        }
        if let Some(limit) = self.q.modified_before_ms {
            match e.modified_ms {
                Some(m) if m < limit => {}
                _ => return,
            }
        }
        self.matched += 1;
        self.hits.push(Hit {
            path: join(dir, &e.name),
            size_bytes: size,
            modified_ms: e.modified_ms,
            kind,
        });
        // Mantém a memória limitada: de tempos em tempos descarta o que já não cabe.
        if self.hits.len() >= MAX_HITS * 4 {
            self.trim();
        }
    }
}

impl Collector<'_> {
    fn trim(&mut self) {
        self.hits
            .sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes).then(a.path.cmp(&b.path)));
        self.hits.truncate(MAX_HITS);
    }
}

pub fn search(
    scanner: &dyn FileSystemScanner,
    q: &SearchQuery,
    ctl: &Control,
    progress: &ScanProgress,
) -> SearchOutcome {
    let mut c = Collector {
        q,
        needle: q
            .name
            .as_ref()
            .map(|n| n.trim().to_lowercase())
            .filter(|n| !n.is_empty()),
        hits: Vec::new(),
        matched: 0,
    };
    let (mut unreadable, mut cancelled) = (0, false);
    for root in &q.roots {
        let s = walk(scanner, root, ctl, progress, true, &mut c);
        unreadable += s.unreadable_dirs;
        cancelled |= s.cancelled;
        if cancelled {
            break;
        }
    }
    c.trim();
    SearchOutcome {
        truncated: c.matched > c.hits.len() as u64,
        matched: c.matched,
        hits: c.hits,
        unreadable_dirs: unreadable,
        cancelled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::fake::{dir, file, Fake};
    use std::collections::HashMap;

    fn fs() -> Fake {
        let mut m = HashMap::new();
        m.insert(
            "C:\\d".to_owned(),
            vec![
                file("Film.MKV", 900, Some(100)),
                file("notes.txt", 5, Some(900)),
                file("setup.exe", 300, Some(100)),
                dir("sub"),
            ],
        );
        m.insert("C:\\d\\sub".into(), vec![file("film2.mp4", 400, None)]);
        Fake(m)
    }
    fn run(q: SearchQuery) -> SearchOutcome {
        search(&fs(), &q, &Control::default(), &ScanProgress::default())
    }
    fn q() -> SearchQuery {
        SearchQuery {
            roots: vec!["C:\\d".into()],
            ..SearchQuery::default()
        }
    }

    #[test]
    fn kinds_follow_the_extension() {
        assert_eq!(kind_of("a.MKV"), FileKind::Video);
        assert_eq!(kind_of("a.tar.gz"), FileKind::Archive);
        assert_eq!(kind_of("semextensao"), FileKind::Other);
        for k in FileKind::ALL {
            assert_eq!(FileKind::from_code(k.code()), Some(k));
        }
    }

    #[test]
    fn name_filter_is_case_insensitive_and_results_are_largest_first() {
        let r = run(SearchQuery {
            name: Some("FILM".into()),
            ..q()
        });
        let sizes: Vec<u64> = r.hits.iter().map(|h| h.size_bytes).collect();
        assert_eq!(sizes, vec![900, 400]);
        assert!(!r.truncated);
    }

    #[test]
    fn size_kind_and_age_filters_combine() {
        let r = run(SearchQuery {
            min_size: 100,
            kinds: vec![FileKind::Installer, FileKind::Video],
            modified_before_ms: Some(500),
            ..q()
        });
        // film2.mp4 não tem data: fica de fora; notes.txt é pequeno e recente.
        let names: Vec<&str> = r.hits.iter().map(|h| h.path.as_str()).collect();
        assert_eq!(names, vec!["C:\\d\\Film.MKV", "C:\\d\\setup.exe"]);
    }

    #[test]
    fn unreadable_roots_are_counted_not_hidden() {
        let r = search(
            &fs(),
            &SearchQuery {
                roots: vec!["C:\\nope".into()],
                ..SearchQuery::default()
            },
            &Control::default(),
            &ScanProgress::default(),
        );
        assert!(r.hits.is_empty());
        assert_eq!(r.unreadable_dirs, 1);
    }
}

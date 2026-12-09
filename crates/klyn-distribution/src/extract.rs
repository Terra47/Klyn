//! Extração de pacote ZIP restrita à pasta de destino.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use crate::DistError;

/// Limites contra pacotes que se expandem demais.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_files: usize,
    pub max_total_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_files: 5_000,
            max_total_bytes: 1024 * 1024 * 1024,
        }
    }
}

/// Extrai `archive` em `dest` (criada se não existir). Recusa entradas com caminho absoluto,
/// `..`, letra de unidade ou ligação simbólica, e confere o tamanho realmente escrito, não o
/// declarado no cabeçalho.
pub fn extract_zip(archive: &Path, dest: &Path, limits: Limits) -> Result<(), DistError> {
    let file = File::open(archive).map_err(|e| DistError::io(archive, e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| DistError::Archive(e.to_string()))?;
    if zip.len() > limits.max_files {
        return Err(DistError::LimitExceeded("número de arquivos"));
    }
    fs::create_dir_all(dest).map_err(|e| DistError::io(dest, e))?;
    let mut total: u64 = 0;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| DistError::Archive(e.to_string()))?;
        let name = entry
            .name()
            .map_err(|e| DistError::Archive(e.to_string()))?
            .to_string();
        let rel = safe_relative(&name).ok_or_else(|| DistError::UnsafeEntry(name.clone()))?;
        if is_symlink(entry.unix_mode()) {
            return Err(DistError::UnsafeEntry(name));
        }
        let out = dest.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| DistError::io(&out, e))?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| DistError::io(parent, e))?;
        }
        let mut dst = File::create(&out).map_err(|e| DistError::io(&out, e))?;
        total += copy_limited(&mut entry, &mut dst, limits.max_total_bytes - total, &out)?;
    }
    Ok(())
}

fn is_symlink(mode: Option<u32>) -> bool {
    matches!(mode, Some(m) if m & 0o170000 == 0o120000)
}

/// Valida o nome bruto da entrada, antes de qualquer normalização da biblioteca: aceita só
/// caminhos relativos sem `..`, sem unidade (`C:`) e sem barra invertida.
fn safe_relative(name: &str) -> Option<std::path::PathBuf> {
    if name.is_empty() || name.contains('\\') || name.contains('\0') {
        return None;
    }
    let mut out = std::path::PathBuf::new();
    for part in name.split('/') {
        match part {
            "" if out.as_os_str().is_empty() => return None,
            "" | "." => continue,
            ".." => return None,
            p if p.contains(':') => return None,
            p => out.push(p),
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn copy_limited(
    src: &mut impl Read,
    dst: &mut impl Write,
    remaining: u64,
    path: &Path,
) -> Result<u64, DistError> {
    let mut buf = [0u8; 64 * 1024];
    let mut written: u64 = 0;
    loop {
        let n = match src.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(DistError::Archive(e.to_string())),
        };
        written += n as u64;
        if written > remaining {
            return Err(DistError::LimitExceeded("tamanho descompactado"));
        }
        dst.write_all(&buf[..n])
            .map_err(|e| DistError::io(path, e))?;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    fn build(entries: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let mut w = zip::ZipWriter::new(tmp.reopen().unwrap());
        for (name, data) in entries {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
        tmp
    }

    #[test]
    fn extracts_nested_files() {
        let z = build(&[("klyn.exe", b"exe"), ("res/a/b.txt", b"b")]);
        let dir = tempfile::tempdir().unwrap();
        extract_zip(z.path(), dir.path(), Limits::default()).unwrap();
        assert_eq!(fs::read(dir.path().join("klyn.exe")).unwrap(), b"exe");
        assert_eq!(fs::read(dir.path().join("res/a/b.txt")).unwrap(), b"b");
    }

    #[test]
    fn rejects_path_traversal_and_absolute_names() {
        for name in ["../fora.txt", "a/../../fora.txt", "/abs.txt", "C:/abs.txt"] {
            let z = build(&[(name, b"x")]);
            let dir = tempfile::tempdir().unwrap();
            let target = dir.path().join("destino");
            let err = extract_zip(z.path(), &target, Limits::default()).unwrap_err();
            assert!(matches!(err, DistError::UnsafeEntry(_)), "{name}: {err}");
            assert!(!dir.path().join("fora.txt").exists());
        }
    }

    #[test]
    fn enforces_file_count_and_size_limits() {
        let z = build(&[("a", b"1"), ("b", b"2"), ("c", b"3")]);
        let dir = tempfile::tempdir().unwrap();
        let few = Limits {
            max_files: 2,
            max_total_bytes: 1000,
        };
        assert!(matches!(
            extract_zip(z.path(), dir.path(), few),
            Err(DistError::LimitExceeded(_))
        ));
        let z = build(&[("big", &[0u8; 5000])]);
        let small = Limits {
            max_files: 10,
            max_total_bytes: 100,
        };
        assert!(matches!(
            extract_zip(z.path(), dir.path(), small),
            Err(DistError::LimitExceeded(_))
        ));
    }
}

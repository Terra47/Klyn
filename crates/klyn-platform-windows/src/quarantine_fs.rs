//! Quarentena em disco (somente `std::fs`): move para a pasta do Klyn e de volta, sem seguir
//! links. Compila em qualquer SO para ser testada no CI de Linux; no Windows, o ponto de
//! reanálise (junction, symlink, OneDrive) é lido dos atributos do arquivo.

use klyn_platform::{Moved, PlatformError, QuarantineFs, Result};
use std::fs;
use std::path::Path;

#[derive(Debug, Default)]
pub struct DiskQuarantine;

#[cfg(windows)]
fn is_link(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

fn io_err(what: &str, e: &std::io::Error) -> PlatformError {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => PlatformError::AccessDenied,
        std::io::ErrorKind::CrossesDevices => {
            PlatformError::Os("o destino está em outro volume; nada foi movido".to_owned())
        }
        _ => PlatformError::Os(format!("{what}: {e}")),
    }
}

/// Soma dos tamanhos, sem entrar em links.
fn tree_bytes(path: &Path, depth: u32) -> u64 {
    if depth > 64 {
        return 0;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if is_link(&meta) {
        return 0;
    }
    if !meta.is_dir() {
        return meta.len();
    }
    let Ok(read) = fs::read_dir(path) else {
        return 0;
    };
    read.flatten()
        .map(|e| tree_bytes(&e.path(), depth + 1))
        .sum()
}

impl QuarantineFs for DiskQuarantine {
    fn move_in(&self, source: &str, stored: &str) -> Result<Moved> {
        let src = Path::new(source);
        let meta =
            fs::symlink_metadata(src).map_err(|e| io_err("não foi possível ler o item", &e))?;
        if is_link(&meta) {
            return Err(PlatformError::Os(
                "o item é um link; links não são movidos".to_owned(),
            ));
        }
        let dst = Path::new(stored);
        if dst.exists() {
            return Err(PlatformError::Os("o destino já existe".to_owned()));
        }
        let bytes = tree_bytes(src, 0);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| io_err("pasta da quarentena", &e))?;
        }
        fs::rename(src, dst).map_err(|e| io_err("mover para a quarentena", &e))?;
        Ok(Moved {
            is_dir: meta.is_dir(),
            bytes,
        })
    }

    fn move_out(&self, stored: &str, original: &str) -> Result<()> {
        let from = Path::new(stored);
        let to = Path::new(original);
        let meta = fs::symlink_metadata(from).map_err(|e| io_err("item guardado", &e))?;
        if is_link(&meta) {
            return Err(PlatformError::Os("o item guardado é um link".to_owned()));
        }
        // `symlink_metadata` também enxerga um link solto no lugar de origem.
        if fs::symlink_metadata(to).is_ok() {
            return Err(PlatformError::Os(
                "já existe algo no lugar de origem; nada foi sobrescrito".to_owned(),
            ));
        }
        match to.parent() {
            Some(p) if p.is_dir() => {}
            _ => {
                return Err(PlatformError::Os(
                    "a pasta de origem não existe mais".to_owned(),
                ))
            }
        }
        fs::rename(from, to).map_err(|e| io_err("restaurar", &e))
    }

    fn remove_stored(&self, stored: &str) -> Result<()> {
        let p = Path::new(stored);
        let meta = match fs::symlink_metadata(p) {
            Ok(m) => m,
            // Já não existe: o objetivo (não ter mais o item) está cumprido.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(io_err("item guardado", &e)),
        };
        if is_link(&meta) || !meta.is_dir() {
            fs::remove_file(p).map_err(|e| io_err("apagar", &e))
        } else {
            fs::remove_dir_all(p).map_err(|e| io_err("apagar", &e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(d: &Path, rel: &str) -> String {
        d.join(rel).to_string_lossy().into_owned()
    }

    #[test]
    fn moves_a_folder_in_and_back_without_overwriting() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("t/sub")).unwrap();
        fs::write(d.path().join("t/sub/a.bin"), vec![0u8; 100]).unwrap();
        fs::write(d.path().join("t/b.bin"), vec![0u8; 20]).unwrap();
        let q = DiskQuarantine;

        let moved = q.move_in(&p(d.path(), "t"), &p(d.path(), "q/1/t")).unwrap();
        assert_eq!(
            moved,
            Moved {
                is_dir: true,
                bytes: 120
            }
        );
        assert!(!d.path().join("t").exists());
        assert!(d.path().join("q/1/t/sub/a.bin").exists());

        fs::create_dir(d.path().join("t")).unwrap(); // algo novo ocupou o lugar
        assert!(q
            .move_out(&p(d.path(), "q/1/t"), &p(d.path(), "t"))
            .is_err());
        assert!(d.path().join("q/1/t").exists(), "nada foi perdido");

        fs::remove_dir(d.path().join("t")).unwrap();
        q.move_out(&p(d.path(), "q/1/t"), &p(d.path(), "t"))
            .unwrap();
        assert!(d.path().join("t/sub/a.bin").exists());
    }

    #[test]
    fn refuses_existing_destination_and_missing_source() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a"), b"x").unwrap();
        fs::create_dir_all(d.path().join("q")).unwrap();
        fs::write(d.path().join("q/a"), b"y").unwrap();
        let q = DiskQuarantine;
        assert!(q.move_in(&p(d.path(), "a"), &p(d.path(), "q/a")).is_err());
        assert!(d.path().join("a").exists());
        assert!(q
            .move_in(&p(d.path(), "nope"), &p(d.path(), "q/n"))
            .is_err());
    }

    #[cfg(unix)]
    #[test]
    fn never_moves_a_link_and_never_follows_it() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir(d.path().join("real")).unwrap();
        fs::write(d.path().join("real/keep.txt"), b"x").unwrap();
        std::os::unix::fs::symlink(d.path().join("real"), d.path().join("lnk")).unwrap();
        let q = DiskQuarantine;
        assert!(q
            .move_in(&p(d.path(), "lnk"), &p(d.path(), "q/lnk"))
            .is_err());
        assert!(d.path().join("real/keep.txt").exists());
        // remover um link guardado remove o link, não o destino
        fs::create_dir_all(d.path().join("q")).unwrap();
        std::os::unix::fs::symlink(d.path().join("real"), d.path().join("q/l2")).unwrap();
        q.remove_stored(&p(d.path(), "q/l2")).unwrap();
        assert!(d.path().join("real/keep.txt").exists());
    }

    #[test]
    fn remove_stored_deletes_tree_and_tolerates_absence() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("q/1/x")).unwrap();
        fs::write(d.path().join("q/1/x/f"), b"1").unwrap();
        let q = DiskQuarantine;
        q.remove_stored(&p(d.path(), "q/1")).unwrap();
        assert!(!d.path().join("q/1").exists());
        q.remove_stored(&p(d.path(), "q/1")).unwrap();
    }
}

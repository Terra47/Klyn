//! Mover arquivos para outra pasta ou outro disco com verificação depois da cópia.
//!
//! Para cada arquivo: copia para um nome temporário no destino, lê origem e cópia por inteiro e
//! compara tamanho e SHA-256. Só se forem idênticos a cópia ganha o nome final e o original é
//! removido. Qualquer falha antes disso apaga a cópia parcial e deixa o original intacto.

use klyn_core::hash::Sha256;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Resultado de um arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveStatus {
    /// Copiado, verificado e original removido.
    Moved,
    /// A cópia está correta no destino, mas o original não pôde ser removido (em uso ou
    /// bloqueado). Nada foi perdido; sobrou um duplicado.
    CopiedOriginalKept,
    /// Não foi movido; o original continua no lugar. O motivo vem em `detail`.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveOutcome {
    pub path: String,
    pub status: MoveStatus,
    pub bytes: u64,
    pub dest: Option<String>,
    pub detail: Option<String>,
}

const PART_SUFFIX: &str = ".klyn-parcial";

/// Move `sources` para `dest_dir`. Cada arquivo é independente: um erro não interrompe os outros.
pub fn move_verified(sources: &[String], dest_dir: &Path) -> Vec<MoveOutcome> {
    sources
        .iter()
        .map(|s| match move_one(Path::new(s), dest_dir) {
            Ok(o) => MoveOutcome {
                path: s.clone(),
                status: o.0,
                bytes: o.1,
                dest: Some(o.2.to_string_lossy().into_owned()),
                detail: o.3,
            },
            Err(e) => MoveOutcome {
                path: s.clone(),
                status: MoveStatus::Failed,
                bytes: 0,
                dest: None,
                detail: Some(e),
            },
        })
        .collect()
}

type Moved = (MoveStatus, u64, PathBuf, Option<String>);

fn move_one(src: &Path, dest_dir: &Path) -> Result<Moved, String> {
    let meta = fs::symlink_metadata(src).map_err(|e| format!("origem ilegível: {e}"))?;
    if !meta.file_type().is_file() {
        return Err("não é um arquivo comum".into());
    }
    let name = src.file_name().ok_or("sem nome de arquivo")?;
    fs::create_dir_all(dest_dir).map_err(|e| format!("destino indisponível: {e}"))?;
    let final_path = free_name(dest_dir, name);
    if final_path == src {
        return Err("origem e destino são o mesmo arquivo".into());
    }
    let mut part = final_path.clone().into_os_string();
    part.push(PART_SUFFIX);
    let part = PathBuf::from(part);

    if let Err(e) = copy_and_verify(src, &part, meta.len()) {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    if let Ok(modified) = meta.modified() {
        if let Ok(f) = fs::OpenOptions::new().write(true).open(&part) {
            let _ = f.set_modified(modified);
        }
    }
    fs::rename(&part, &final_path).map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("não foi possível concluir a cópia: {e}")
    })?;
    match fs::remove_file(src) {
        Ok(()) => Ok((MoveStatus::Moved, meta.len(), final_path, None)),
        Err(e) => Ok((
            MoveStatus::CopiedOriginalKept,
            meta.len(),
            final_path,
            Some(format!("original não removido: {e}")),
        )),
    }
}

/// `nome.ext`, ou `nome (2).ext`, `nome (3).ext`... se já existir (também como parcial).
fn free_name(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let first = dir.join(name);
    if !taken(&first) {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned());
    let ext = p.extension().map(|e| e.to_string_lossy().into_owned());
    let stem = stem.unwrap_or_default();
    for n in 2..10_000 {
        let candidate = match &ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let path = dir.join(candidate);
        if !taken(&path) {
            return path;
        }
    }
    first
}

fn taken(path: &Path) -> bool {
    let mut part = path.as_os_str().to_os_string();
    part.push(PART_SUFFIX);
    path.exists() || Path::new(&part).exists()
}

fn copy_and_verify(src: &Path, part: &Path, expected_len: u64) -> Result<(), String> {
    let copied = fs::copy(src, part).map_err(|e| format!("falha ao copiar: {e}"))?;
    if copied != expected_len {
        return Err("a cópia saiu com tamanho diferente (o arquivo mudou durante a cópia)".into());
    }
    // No Windows, FlushFileBuffers exige acesso de escrita; abrir só para leitura falha.
    fs::OpenOptions::new()
        .write(true)
        .open(part)
        .and_then(|f| f.sync_all())
        .map_err(|e| format!("falha ao gravar no disco: {e}"))?;
    let (a, la) = hash_file(src).map_err(|e| format!("falha ao reler a origem: {e}"))?;
    let (b, lb) = hash_file(part).map_err(|e| format!("falha ao reler a cópia: {e}"))?;
    if la != lb || a != b {
        return Err("a verificação depois da cópia falhou; o original foi mantido".into());
    }
    Ok(())
}

fn hash_file(path: &Path) -> io::Result<([u8; 32], u64)> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        total += n as u64;
    }
    Ok((h.finish(), total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_verifies_and_removes_the_original() {
        let src_dir = tempfile::tempdir().unwrap();
        let dst_dir = tempfile::tempdir().unwrap();
        let src = src_dir.path().join("a.bin");
        fs::write(&src, vec![7u8; 3_000_000]).unwrap();
        let out = move_verified(&[src.to_string_lossy().into_owned()], dst_dir.path());
        assert_eq!(out[0].status, MoveStatus::Moved);
        assert_eq!(out[0].bytes, 3_000_000);
        assert!(!src.exists());
        assert_eq!(
            fs::read(dst_dir.path().join("a.bin")).unwrap().len(),
            3_000_000
        );
        assert!(!dst_dir.path().join(format!("a.bin{PART_SUFFIX}")).exists());
    }

    #[test]
    fn keeps_existing_files_by_choosing_a_free_name() {
        let src_dir = tempfile::tempdir().unwrap();
        let dst_dir = tempfile::tempdir().unwrap();
        fs::write(dst_dir.path().join("a.txt"), b"antigo").unwrap();
        let src = src_dir.path().join("a.txt");
        fs::write(&src, b"novo").unwrap();
        let out = move_verified(&[src.to_string_lossy().into_owned()], dst_dir.path());
        assert_eq!(out[0].status, MoveStatus::Moved);
        assert_eq!(fs::read(dst_dir.path().join("a.txt")).unwrap(), b"antigo");
        assert_eq!(fs::read(dst_dir.path().join("a (2).txt")).unwrap(), b"novo");
    }

    #[test]
    fn a_missing_or_non_file_source_fails_and_leaves_nothing_behind() {
        let src_dir = tempfile::tempdir().unwrap();
        let dst_dir = tempfile::tempdir().unwrap();
        let missing = src_dir.path().join("nao-existe.txt");
        let folder = src_dir.path().join("pasta");
        fs::create_dir(&folder).unwrap();
        let out = move_verified(
            &[
                missing.to_string_lossy().into_owned(),
                folder.to_string_lossy().into_owned(),
            ],
            dst_dir.path(),
        );
        assert!(out.iter().all(|o| o.status == MoveStatus::Failed));
        assert!(folder.exists());
        assert_eq!(fs::read_dir(dst_dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_name_taken_by_the_source_itself_gets_a_free_name() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("x.txt");
        fs::write(&src, b"x").unwrap();
        let out = move_verified(&[src.to_string_lossy().into_owned()], dir.path());
        // Nome ocupado pelo próprio arquivo: vai para "x (2).txt" em vez de se sobrepor.
        assert_eq!(out[0].status, MoveStatus::Moved);
        assert!(dir.path().join("x (2).txt").exists());
        assert!(!src.exists());
    }
}

//! Leitura de diretórios sem seguir links, junctions ou outros pontos de reanálise.

use klyn_core::path::NormalizedPath;
use klyn_platform::model::DirEntry;
use klyn_platform::{FileSystemScanner, PlatformError};
use std::os::windows::fs::MetadataExt;

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

#[derive(Debug, Default)]
pub struct WindowsScanner;

impl FileSystemScanner for WindowsScanner {
    fn list_dir(&self, path: &str) -> klyn_platform::Result<Vec<DirEntry>> {
        // Só caminhos absolutos e bem formados; UNC/dispositivos são recusados.
        NormalizedPath::parse(path)
            .map_err(|e| PlatformError::Os(format!("caminho inválido: {e}")))?;

        let read = std::fs::read_dir(path).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => PlatformError::AccessDenied,
            _ => PlatformError::Os(format!("não foi possível listar o diretório: {e}")),
        })?;

        let mut out = Vec::new();
        for entry in read.flatten() {
            // `symlink_metadata` não segue o link: descreve o próprio ponto de reanálise.
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            let is_link = meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
            out.push(DirEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir: meta.is_dir() && !is_link,
                is_link,
                size_bytes: (meta.is_file() && !is_link).then_some(meta.len()),
                modified_ms: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .and_then(|d| u64::try_from(d.as_millis()).ok()),
            });
        }
        Ok(out)
    }
}

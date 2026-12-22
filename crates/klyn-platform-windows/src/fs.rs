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
            // Só link de verdade (symlink ou junction) é pulado. Arquivos do OneDrive, compactados
            // pelo Windows (WOF) e outros pontos de reanálise comuns são arquivos normais.
            let is_link = is_real_link(&meta);
            let hardlink_id = (meta.is_file() && !is_link)
                .then(|| hardlink_id(&entry.path()))
                .flatten();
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
                hardlink_id,
            });
        }
        Ok(out)
    }
}

/// `true` para symlink e junction (a tag de reanálise é "substituta de nome"); `false` para
/// arquivos e pastas comuns e para reparse points que não redirecionam (nuvem, WOF, dedup).
fn is_real_link(meta: &std::fs::Metadata) -> bool {
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 && meta.file_type().is_symlink()
}

/// Identidade (volume + índice) de um arquivo com mais de um nome; `None` para arquivos comuns
/// ou quando não dá para consultar. Abre o arquivo só com direito de ler atributos (não lê o
/// conteúdo) e só é chamado para arquivos, nunca para links.
fn hardlink_id(path: &std::path::Path) -> Option<u128> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
        FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: `wide` é terminada em zero e vive até o fim da chamada; o handle é fechado abaixo.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
    }
    .ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: handle válido recém-aberto; `info` é um buffer de saída do tamanho correto.
    let ok = unsafe { GetFileInformationByHandle(handle, &mut info) }.is_ok();
    // SAFETY: handle aberto acima e ainda não fechado.
    let _ = unsafe { CloseHandle(handle) };
    if !ok || info.nNumberOfLinks <= 1 {
        return None;
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Some((u128::from(info.dwVolumeSerialNumber) << 64) | u128::from(index))
}

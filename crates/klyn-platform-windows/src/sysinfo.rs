//! Memória, tempo ligado e volumes via APIs do Windows.

use klyn_platform::model::{MemoryInfo, UptimeInfo, VolumeInfo};
use klyn_platform::PlatformError;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};

const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOVABLE: u32 = 2;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn memory() -> Result<MemoryInfo, PlatformError> {
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` é válido e `dwLength` está preenchido como a API exige.
    unsafe { GlobalMemoryStatusEx(&mut status) }
        .map_err(|e| PlatformError::Os(format!("GlobalMemoryStatusEx falhou: {e}")))?;
    Ok(MemoryInfo {
        total_bytes: status.ullTotalPhys,
        used_bytes: status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
        source: "GlobalMemoryStatusEx".into(),
    })
}

pub fn uptime() -> Result<UptimeInfo, PlatformError> {
    // SAFETY: função sem parâmetros e sem efeitos colaterais.
    let millis = unsafe { GetTickCount64() };
    Ok(UptimeInfo {
        seconds: millis / 1000,
    })
}

pub fn volumes() -> Result<Vec<VolumeInfo>, PlatformError> {
    // SAFETY: função sem parâmetros.
    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(PlatformError::Os("GetLogicalDrives falhou".into()));
    }
    let system_drive = std::env::var("SystemDrive")
        .unwrap_or_else(|_| "C:".into())
        .to_uppercase();

    let mut out = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = format!("{letter}:\\");
        let root_w = wide(&root);
        // SAFETY: `root_w` é uma string terminada em zero que vive durante a chamada.
        let kind = unsafe { GetDriveTypeW(PCWSTR(root_w.as_ptr())) };
        if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
            continue;
        }

        let (mut free_to_caller, mut total, mut free) = (0u64, 0u64, 0u64);
        // SAFETY: ponteiros para variáveis locais válidas; `root_w` terminada em zero.
        let sized = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(root_w.as_ptr()),
                Some(&mut free_to_caller),
                Some(&mut total),
                Some(&mut free),
            )
        };
        if sized.is_err() || total == 0 {
            // Sem mídia ou ilegível: não se inventa tamanho.
            continue;
        }

        let mut label = [0u16; 261];
        let mut fs = [0u16; 261];
        // SAFETY: buffers locais com tamanho informado implicitamente pelos slices.
        let info = unsafe {
            GetVolumeInformationW(
                PCWSTR(root_w.as_ptr()),
                Some(&mut label),
                None,
                None,
                None,
                Some(&mut fs),
            )
        };
        let (label, fs) = if info.is_ok() {
            let l = from_wide(&label);
            let f = from_wide(&fs);
            ((!l.is_empty()).then_some(l), (!f.is_empty()).then_some(f))
        } else {
            (None, None)
        };

        out.push(VolumeInfo {
            mount: root,
            label,
            file_system: fs,
            total_bytes: total,
            free_bytes: free,
            is_system: format!("{letter}:") == system_drive,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_wide_stops_at_nul() {
        assert_eq!(from_wide(&[72, 105, 0, 88]), "Hi");
    }
}

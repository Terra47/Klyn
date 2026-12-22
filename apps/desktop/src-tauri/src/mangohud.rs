//! MangoHud no Linux: detectar e gerar o `MangoHud.conf`. Só o Linux tem o recurso; nas outras
//! plataformas os comandos respondem que não há suporte, sem valores simulados.

use serde::{Deserialize, Serialize};
use specta::Type;

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MangoStatusDto {
    pub binary: Option<String>,
    pub layer_installed: bool,
    pub flatpak_extension: bool,
    pub config_path: Option<String>,
    pub config_exists: bool,
    pub config_is_klyn: bool,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MangoOptionsDto {
    pub fps: bool,
    pub frame_time: bool,
    pub cpu_usage: bool,
    pub cpu_temp: bool,
    pub gpu_usage: bool,
    pub gpu_temp: bool,
    pub vram: bool,
    pub ram: bool,
    pub position: String,
    pub font_size: u32,
    pub start_hidden: bool,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MangoSaveDto {
    pub path: String,
    /// Caminho da cópia do arquivo anterior, quando ele não era do Klyn.
    pub backup: Option<String>,
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use klyn_platform_linux::mangohud as m;

    impl From<MangoOptionsDto> for m::MangoOptions {
        fn from(o: MangoOptionsDto) -> Self {
            Self {
                fps: o.fps,
                frame_time: o.frame_time,
                cpu_usage: o.cpu_usage,
                cpu_temp: o.cpu_temp,
                gpu_usage: o.gpu_usage,
                gpu_temp: o.gpu_temp,
                vram: o.vram,
                ram: o.ram,
                position: o.position,
                font_size: o.font_size,
                start_hidden: o.start_hidden,
            }
        }
    }

    pub fn status() -> Result<MangoStatusDto, String> {
        let s = m::detect();
        let text = |p: Option<std::path::PathBuf>| p.map(|p| p.display().to_string());
        Ok(MangoStatusDto {
            binary: text(s.binary),
            layer_installed: s.layer_installed,
            flatpak_extension: s.flatpak_extension,
            config_path: text(s.config_path),
            config_exists: s.config_exists,
            config_is_klyn: s.config_is_klyn,
        })
    }

    pub fn preview(options: MangoOptionsDto) -> Result<String, String> {
        Ok(m::render_config(&options.into()))
    }

    pub fn save(options: MangoOptionsDto) -> Result<MangoSaveDto, String> {
        let path = m::config_path().ok_or("pasta de configuração do usuário não encontrada")?;
        let content = m::render_config(&options.into());
        let backup = m::write_config(&path, &content).map_err(|e| e.to_string())?;
        Ok(MangoSaveDto {
            path: path.display().to_string(),
            backup: backup.map(|b| b.display().to_string()),
        })
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;
    const MSG: &str = "MangoHud só existe no Linux";
    pub fn status() -> Result<MangoStatusDto, String> {
        Err(MSG.into())
    }
    pub fn preview(_: MangoOptionsDto) -> Result<String, String> {
        Err(MSG.into())
    }
    pub fn save(_: MangoOptionsDto) -> Result<MangoSaveDto, String> {
        Err(MSG.into())
    }
}

/// Procura o MangoHud e a configuração do usuário. Só leitura.
#[tauri::command]
#[specta::specta]
pub async fn mangohud_status() -> Result<MangoStatusDto, String> {
    tauri::async_runtime::spawn_blocking(imp::status)
        .await
        .map_err(|e| e.to_string())?
}

/// Texto do `MangoHud.conf` que seria gravado com estas escolhas. Não altera nada.
#[tauri::command]
#[specta::specta]
pub fn mangohud_preview(options: MangoOptionsDto) -> Result<String, String> {
    imp::preview(options)
}

/// Grava o `MangoHud.conf` do usuário (a pedido). Um arquivo que não é do Klyn é copiado antes.
#[tauri::command]
#[specta::specta]
pub async fn mangohud_save(options: MangoOptionsDto) -> Result<MangoSaveDto, String> {
    tauri::async_runtime::spawn_blocking(move || imp::save(options))
        .await
        .map_err(|e| e.to_string())?
}

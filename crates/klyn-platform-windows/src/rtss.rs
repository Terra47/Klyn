//! FPS que o RTSS já mede, lido da memória compartilhada pública dele (somente leitura). Se o
//! RTSS não estiver aberto, não há leitura. O Klyn não instala, não baixa e não controla o RTSS.

use klyn_core::rtss::{parse, pick};
use windows::core::{w, PCWSTR};
use windows::Win32::System::SystemInformation::GetTickCount;

/// Só o começo da memória importa (cabeçalho e tabela de apps); o resto é a área de texto.
const READ_BYTES: usize = 192 * 1024;

fn names() -> [PCWSTR; 1] {
    [w!("RTSSSharedMemoryV2")]
}

/// O RTSS está aberto (o objeto compartilhado dele existe).
pub fn is_running() -> bool {
    matches!(
        crate::temperature::read_mapping_max(&names(), 4096),
        Ok(Some(_))
    )
}

/// FPS do jogo em primeiro plano segundo o RTSS. `None` quando o RTSS não está aberto, não mede
/// esse programa agora ou o formato não é o conhecido: nunca uma estimativa.
pub fn foreground_fps(foreground_pid: Option<u32>) -> Option<f64> {
    let bytes = crate::temperature::read_mapping_max(&names(), READ_BYTES)
        .ok()
        .flatten()?;
    // SAFETY: sem parâmetros; devolve o relógio do sistema em milissegundos.
    let now = unsafe { GetTickCount() };
    let apps = parse(&bytes, now).ok()?;
    pick(&apps, foreground_pid).map(|a| a.fps)
}

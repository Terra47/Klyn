//! Memória pelo próprio kernel (`NtQuerySystemInformation`), sem depender dos contadores de
//! desempenho do registro. É a alternativa quando o PDH não encontra o objeto `Memory`
//! (erro 0xC0000BB8), o que acontece em instalações com contadores desativados ou danificados.
//!
//! As estruturas não são documentadas pela Microsoft; os campos seguem as definições públicas
//! usadas por Process Hacker e ReactOS. Qualquer tamanho ou resultado inesperado vira erro.

use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SYSTEM_INFORMATION_CLASS};

const SYSTEM_PERFORMANCE_INFORMATION: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(2);
const SYSTEM_MEMORY_LIST_INFORMATION: SYSTEM_INFORMATION_CLASS = SYSTEM_INFORMATION_CLASS(80);
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004u32 as i32;

/// Listas de páginas, em número de páginas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryLists {
    pub free_and_zero_pages: u64,
    pub modified_pages: u64,
    pub standby_pages: u64,
}

/// `SYSTEM_MEMORY_LIST_INFORMATION`.
#[repr(C)]
#[derive(Default)]
struct RawLists {
    zero_page_count: usize,
    free_page_count: usize,
    modified_page_count: usize,
    modified_no_write_page_count: usize,
    bad_page_count: usize,
    page_count_by_priority: [usize; 8],
    repurposed_pages_by_priority: [usize; 8],
    modified_page_count_page_file: usize,
}

/// Soma pura, testável em qualquer plataforma.
fn lists_from(raw: &RawLists) -> MemoryLists {
    MemoryLists {
        free_and_zero_pages: (raw.zero_page_count as u64)
            .saturating_add(raw.free_page_count as u64),
        modified_pages: (raw.modified_page_count as u64)
            .saturating_add(raw.modified_no_write_page_count as u64),
        standby_pages: raw
            .page_count_by_priority
            .iter()
            .fold(0u64, |a, p| a.saturating_add(*p as u64)),
    }
}

pub fn memory_lists() -> Result<MemoryLists, String> {
    let mut raw = RawLists::default();
    let mut returned = 0u32;
    // SAFETY: `raw` é uma estrutura `repr(C)` válida para escrita com o tamanho informado.
    let status = unsafe {
        NtQuerySystemInformation(
            SYSTEM_MEMORY_LIST_INFORMATION,
            std::ptr::addr_of_mut!(raw).cast(),
            std::mem::size_of::<RawLists>() as u32,
            &mut returned,
        )
    };
    if status.0 != 0 {
        return Err(format!(
            "NtQuerySystemInformation(MemoryList) falhou (0x{:08X})",
            status.0 as u32
        ));
    }
    Ok(lists_from(&raw))
}

/// Páginas lidas do disco desde a inicialização (`PageReadCount`), para calcular a taxa
/// entre duas leituras. O campo fica no deslocamento 80 de `SYSTEM_PERFORMANCE_INFORMATION`.
pub fn page_reads_total() -> Result<u64, String> {
    // O tamanho da estrutura varia entre versões do Windows; pedimos com folga e, se o sistema
    // reclamar, usamos o tamanho que ele informar.
    let mut buf = vec![0u64; 1024 / 8];
    let mut len = (buf.len() * 8) as u32;
    for _ in 0..2 {
        let mut returned = 0u32;
        // SAFETY: `buf` tem `len` bytes e alinhamento de 8.
        let status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_PERFORMANCE_INFORMATION,
                buf.as_mut_ptr().cast(),
                len,
                &mut returned,
            )
        };
        if status.0 == STATUS_INFO_LENGTH_MISMATCH && returned > len && returned <= 8192 {
            buf = vec![0u64; (returned as usize).div_ceil(8)];
            len = (buf.len() * 8) as u32;
            continue;
        }
        if status.0 != 0 {
            return Err(format!(
                "NtQuerySystemInformation(Performance) falhou (0x{:08X})",
                status.0 as u32
            ));
        }
        // 80 / 8 = 10: o campo é um u32 no início do 11º u64 (little-endian).
        let word = buf[10];
        return Ok(u64::from(word as u32));
    }
    Err("NtQuerySystemInformation(Performance): tamanho inesperado".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_lists() {
        let raw = RawLists {
            zero_page_count: 10,
            free_page_count: 5,
            modified_page_count: 3,
            modified_no_write_page_count: 1,
            page_count_by_priority: [1, 2, 3, 4, 5, 6, 7, 8],
            ..Default::default()
        };
        assert_eq!(
            lists_from(&raw),
            MemoryLists {
                free_and_zero_pages: 15,
                modified_pages: 4,
                standby_pages: 36
            }
        );
    }

    /// Roda no Windows de verdade (CI): a alternativa ao PDH precisa funcionar sozinha.
    #[test]
    #[allow(clippy::unwrap_used, clippy::expect_used)]
    fn kernel_readers_work_on_this_machine() {
        let l = memory_lists().expect("listas de memória do kernel");
        assert!(l.free_and_zero_pages + l.standby_pages + l.modified_pages > 0);
        let reads = page_reads_total().expect("leituras de página do kernel");
        assert!(reads > 0, "o sistema já leu páginas do disco desde o boot");
    }
}

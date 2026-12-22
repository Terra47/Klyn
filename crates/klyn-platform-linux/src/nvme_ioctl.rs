//! Tabela de saúde NVMe lida direto pelo ioctl `NVME_IOCTL_ADMIN_CMD` (Get Log Page, página
//! SMART/Health 0x02), sem passar pelo `smartctl`. É um complemento, não uma substituição:
//! funciona só quando o sistema já deixa o disco responder a esse ioctl sem privilégio extra
//! (varia por distro/udev); quando não deixa, a chamada falha e o Klyn continua caindo no
//! `smartctl` como antes. Discos SATA/ATA continuam só com `smartctl`: o comando aqui é
//! específico do NVMe.

use klyn_core::smart::SmartAttr;
use klyn_platform::model::{DiskHealthInfo, DiskHealthState};
use std::ffi::CString;

/// `NVME_IOCTL_ADMIN_CMD` (`_IOWR('N', 0x41, struct nvme_admin_cmd)`), fixo no ABI do kernel
/// Linux para x86_64/aarch64 (mesmo valor usado por `nvme-cli`/`smartmontools`).
const NVME_IOCTL_ADMIN_CMD: libc::c_ulong = 0xC048_4E41;
const OP_GET_LOG_PAGE: u8 = 0x02;
const LOG_PAGE_SMART_HEALTH: u32 = 0x02;
const HEALTH_LOG_BYTES: u32 = 512;

#[repr(C)]
#[derive(Default)]
struct NvmeAdminCmd {
    opcode: u8,
    flags: u8,
    rsvd1: u16,
    nsid: u32,
    cdw2: u32,
    cdw3: u32,
    metadata: u64,
    addr: u64,
    metadata_len: u32,
    data_len: u32,
    cdw10: u32,
    cdw11: u32,
    cdw12: u32,
    cdw13: u32,
    cdw14: u32,
    cdw15: u32,
    timeout_ms: u32,
    result: u32,
}

/// `nvme0n1` -> `nvme0` (o ioctl é no dispositivo da controladora, não na partição/namespace).
fn controller_device(name: &str) -> Option<String> {
    let rest = name.strip_prefix("nvme")?;
    let (controller, _namespace) = rest.split_once('n')?;
    (!controller.is_empty() && controller.bytes().all(|b| b.is_ascii_digit()))
        .then(|| format!("nvme{controller}"))
}

/// Lê a página de log SMART/Health (512 bytes) de um controlador NVMe. `None` sem permissão,
/// sem suporte do kernel/driver, ou qualquer outra falha: nunca é tratado como "disco com
/// problema", só como "sem leitura por este caminho".
fn read_health_log(controller: &str) -> Option<[u8; 512]> {
    let path = format!("/dev/{controller}");
    let cpath = CString::new(path).ok()?;
    // SAFETY: `cpath` é uma string C válida terminada em zero; `O_RDONLY` não dá acesso de
    // escrita ao dispositivo.
    let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY) };
    if fd < 0 {
        return None;
    }
    struct Fd(i32);
    impl Drop for Fd {
        fn drop(&mut self) {
            // SAFETY: `self.0` veio de `open` acima e só é fechado aqui.
            unsafe {
                libc::close(self.0);
            }
        }
    }
    let fd = Fd(fd);

    let mut buf = [0u8; 512];
    let numdl = (HEALTH_LOG_BYTES / 4) - 1; // "Number of Dwords Lower", base 0.
    let cmd = NvmeAdminCmd {
        opcode: OP_GET_LOG_PAGE,
        nsid: 0xFFFF_FFFF, // log de controladora, independente de namespace.
        addr: buf.as_mut_ptr() as u64,
        data_len: HEALTH_LOG_BYTES,
        cdw10: (numdl << 16) | LOG_PAGE_SMART_HEALTH,
        ..NvmeAdminCmd::default()
    };
    // SAFETY: `cmd.addr` aponta para `buf`, que vive até o fim desta função e tem exatamente
    // `cmd.data_len` bytes; o kernel só lê o namespace/log pedidos e escreve em `buf`.
    let rc = unsafe { libc::ioctl(fd.0, NVME_IOCTL_ADMIN_CMD, &cmd) };
    (rc == 0 && cmd.result == 0).then_some(buf)
}

fn le_u64(buf: &[u8; 512], offset: usize) -> u64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&buf[offset..offset + 8]);
    u64::from_le_bytes(bytes)
}

/// Aplica a página de log lida ao disco, no mesmo formato que `smart::apply` usaria para NVMe.
fn apply_log(info: &mut DiskHealthInfo, log: &[u8; 512]) {
    let critical_warning = log[0];
    let temp_kelvin = u16::from_le_bytes([log[1], log[2]]);
    let percentage_used = log[5];
    let power_on_hours = le_u64(log, 128);
    let media_errors = le_u64(log, 160);

    info.smart = Vec::<SmartAttr>::new();
    info.smart_note = None;
    if temp_kelvin > 0 {
        info.temperature_c = Some(u32::from(temp_kelvin).saturating_sub(273));
    }
    info.power_on_hours = Some(power_on_hours);
    info.wear_percent = Some(u32::from(percentage_used).min(100));
    info.read_errors = Some(media_errors);
    let unhealthy = critical_warning != 0;
    info.predict_failure = Some(unhealthy);
    info.health = if unhealthy {
        DiskHealthState::Unhealthy
    } else {
        DiskHealthState::Healthy
    };
}

/// Tenta ler a saúde NVMe pelo ioctl direto. Devolve `true` se conseguiu (e já aplicou os
/// dados); `false` deixa o disco como estava, para o chamador seguir com o `smartctl`.
pub fn try_apply(info: &mut DiskHealthInfo) -> bool {
    let Some(dev) = info.device.as_deref() else {
        return false;
    };
    let Some(controller) = controller_device(dev) else {
        return false;
    };
    let Some(log) = read_health_log(&controller) else {
        return false;
    };
    apply_log(info, &log);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controller_device_from_namespace() {
        assert_eq!(controller_device("nvme0n1"), Some("nvme0".into()));
        assert_eq!(controller_device("nvme12n3"), Some("nvme12".into()));
        assert_eq!(controller_device("sda"), None);
        assert_eq!(controller_device("nvme0"), None);
    }

    #[test]
    fn health_log_parses_temperature_and_warning() {
        let mut log = [0u8; 512];
        log[0] = 0; // sem alerta crítico
        let kelvin: u16 = 308; // 35 C
        log[1..3].copy_from_slice(&kelvin.to_le_bytes());
        log[5] = 7; // percentage_used
        log[128..136].copy_from_slice(&1234u64.to_le_bytes());
        log[160..168].copy_from_slice(&2u64.to_le_bytes());

        let mut info = DiskHealthInfo {
            name: "x".into(),
            device: Some("nvme0n1".into()),
            media_type: None,
            bus_type: None,
            size_bytes: None,
            health: DiskHealthState::Unknown,
            temperature_c: None,
            wear_percent: None,
            power_on_hours: None,
            read_errors: None,
            write_errors: None,
            predict_failure: None,
            smart: Vec::new(),
            smart_note: None,
        };
        apply_log(&mut info, &log);
        assert_eq!(info.temperature_c, Some(35));
        assert_eq!(info.wear_percent, Some(7));
        assert_eq!(info.power_on_hours, Some(1234));
        assert_eq!(info.read_errors, Some(2));
        assert_eq!(info.health, DiskHealthState::Healthy);

        log[0] = 1;
        apply_log(&mut info, &log);
        assert_eq!(info.health, DiskHealthState::Unhealthy);
    }

    #[test]
    fn without_access_never_panics() {
        // Neste ambiente de CI não há /dev/nvme*; o importante é devolver `false`.
        let mut info = DiskHealthInfo {
            name: "x".into(),
            device: Some("nvme0n1".into()),
            media_type: None,
            bus_type: None,
            size_bytes: None,
            health: DiskHealthState::Unknown,
            temperature_c: None,
            wear_percent: None,
            power_on_hours: None,
            read_errors: None,
            write_errors: None,
            predict_failure: None,
            smart: Vec::new(),
            smart_note: None,
        };
        assert!(!try_apply(&mut info));
    }
}

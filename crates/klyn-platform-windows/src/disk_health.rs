//! Saúde dos discos pelo namespace de armazenamento do Windows (`MSFT_PhysicalDisk` e
//! `MSFT_StorageReliabilityCounter`). Somente leitura. Nem todo disco informa temperatura,
//! desgaste ou erros: o que faltar fica ausente, nunca inventado.

use klyn_platform::model::{DiskHealthInfo, DiskHealthState};
use klyn_platform::{DiskHealthSource, PlatformError};
use serde::Deserialize;
use wmi::WMIConnection;

const NAMESPACE: &str = r"ROOT\Microsoft\Windows\Storage";

#[derive(Debug, Default)]
pub struct WindowsDiskHealth;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PhysicalDisk {
    friendly_name: Option<String>,
    device_id: Option<String>,
    media_type: Option<u16>,
    bus_type: Option<u16>,
    health_status: Option<u16>,
    size: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Reliability {
    device_id: Option<String>,
    temperature: Option<u8>,
    wear: Option<u8>,
    power_on_hours: Option<u32>,
    read_errors_total: Option<u64>,
    write_errors_total: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DriveRow {
    index: Option<u32>,
    #[serde(rename = "PNPDeviceID")]
    pnp_device_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SmartBlock {
    instance_name: Option<String>,
    vendor_specific: Option<Vec<u8>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PredictStatus {
    instance_name: Option<String>,
    predict_failure: Option<bool>,
}

/// SMART de discos ATA/SATA (somente leitura): tabela, limites e "PredictFailure". O Windows só
/// entrega isso a quem é administrador; sem isso o resultado vem com o motivo, nunca com valores.
struct SmartSet {
    data: Vec<SmartBlock>,
    thresholds: Vec<SmartBlock>,
    status: Vec<PredictStatus>,
}

fn read_smart() -> Result<SmartSet, String> {
    let w = WMIConnection::with_namespace_path(r"ROOT\WMI").map_err(|e| e.to_string())?;
    let data: Vec<SmartBlock> = w
        .raw_query("SELECT InstanceName, VendorSpecific FROM MSStorageDriver_FailurePredictData")
        .map_err(|e| e.to_string())?;
    let thresholds: Vec<SmartBlock> = w
        .raw_query(
            "SELECT InstanceName, VendorSpecific FROM MSStorageDriver_FailurePredictThresholds",
        )
        .unwrap_or_default();
    let status: Vec<PredictStatus> = w
        .raw_query("SELECT InstanceName, PredictFailure FROM MSStorageDriver_FailurePredictStatus")
        .unwrap_or_default();
    Ok(SmartSet {
        data,
        thresholds,
        status,
    })
}

fn same_instance(instance: &Option<String>, pnp: &str) -> bool {
    instance
        .as_deref()
        .is_some_and(|i| i.to_lowercase().starts_with(&pnp.to_lowercase()))
}

fn media_type(v: Option<u16>) -> Option<String> {
    match v? {
        3 => Some("HDD".into()),
        4 => Some("SSD".into()),
        5 => Some("SCM".into()),
        _ => None,
    }
}

fn bus_type(v: Option<u16>) -> Option<String> {
    match v? {
        3 => Some("ATA".into()),
        7 => Some("USB".into()),
        8 => Some("RAID".into()),
        11 => Some("SATA".into()),
        17 => Some("NVMe".into()),
        _ => None,
    }
}

fn health(v: Option<u16>) -> DiskHealthState {
    match v {
        Some(0) => DiskHealthState::Healthy,
        Some(1) => DiskHealthState::Warning,
        Some(2) => DiskHealthState::Unhealthy,
        _ => DiskHealthState::Unknown,
    }
}

fn collect() -> Result<Vec<DiskHealthInfo>, PlatformError> {
    let _lock = crate::com::lock();
    let wmi = WMIConnection::with_namespace_path(NAMESPACE).map_err(|e| {
        PlatformError::Os(format!(
            "não foi possível abrir o WMI de armazenamento: {e}"
        ))
    })?;
    let disks: Vec<PhysicalDisk> = wmi
        .raw_query(
            "SELECT FriendlyName, DeviceId, MediaType, BusType, HealthStatus, Size FROM MSFT_PhysicalDisk",
        )
        .map_err(|e| PlatformError::Os(format!("consulta de discos falhou: {e}")))?;
    // Contadores são opcionais: sem eles ficam só os dados básicos.
    let counters: Vec<Reliability> = wmi
        .raw_query(
            "SELECT DeviceId, Temperature, Wear, PowerOnHours, ReadErrorsTotal, WriteErrorsTotal FROM MSFT_StorageReliabilityCounter",
        )
        .unwrap_or_default();

    // Mapa disco -> instância SMART pelo PNPDeviceID do Win32_DiskDrive (índice = DeviceId).
    let drives: Vec<DriveRow> = WMIConnection::new()
        .ok()
        .and_then(|c| {
            c.raw_query("SELECT Index, PNPDeviceID FROM Win32_DiskDrive")
                .ok()
        })
        .unwrap_or_default();
    let smart = read_smart();

    Ok(disks
        .into_iter()
        .filter_map(|d| {
            let name = d.friendly_name?.trim().to_owned();
            if name.is_empty() {
                return None;
            }
            let c = counters
                .iter()
                .find(|c| c.device_id.is_some() && c.device_id == d.device_id);
            let pnp = drives
                .iter()
                .find(|r| r.index.map(|i| i.to_string()) == d.device_id)
                .and_then(|r| r.pnp_device_id.clone());
            let (mut predict_failure, mut attrs, mut smart_note) = (None, Vec::new(), None);
            match (&smart, pnp.as_deref()) {
                (Err(e), _) => {
                    let denied = e.contains("0x80041003") || e.to_lowercase().contains("denied");
                    smart_note = Some(if denied { "needsAdmin" } else { "unreadable" }.to_owned());
                }
                (Ok(set), Some(pnp)) => {
                    let block = set
                        .data
                        .iter()
                        .find(|b| same_instance(&b.instance_name, pnp));
                    match block.and_then(|b| b.vendor_specific.as_deref()) {
                        Some(bytes) => {
                            let th = set
                                .thresholds
                                .iter()
                                .find(|b| same_instance(&b.instance_name, pnp))
                                .and_then(|b| b.vendor_specific.as_deref());
                            attrs = klyn_core::smart::parse_smart(bytes, th);
                            predict_failure = set
                                .status
                                .iter()
                                .find(|s| same_instance(&s.instance_name, pnp))
                                .and_then(|s| s.predict_failure);
                        }
                        None => smart_note = Some("notAta".to_owned()),
                    }
                }
                (Ok(_), None) => smart_note = Some("unreadable".to_owned()),
            }
            Some(DiskHealthInfo {
                device: None,
                name,
                media_type: media_type(d.media_type),
                bus_type: bus_type(d.bus_type),
                size_bytes: d.size,
                health: health(d.health_status),
                // Temperatura 0 e desgaste 255 são "não informado" em alguns discos.
                temperature_c: c
                    .and_then(|c| c.temperature)
                    .filter(|t| *t > 0)
                    .map(u32::from),
                wear_percent: c.and_then(|c| c.wear).filter(|w| *w <= 100).map(u32::from),
                power_on_hours: c.and_then(|c| c.power_on_hours).map(u64::from),
                read_errors: c.and_then(|c| c.read_errors_total),
                write_errors: c.and_then(|c| c.write_errors_total),
                predict_failure,
                smart: attrs,
                smart_note,
            })
        })
        .collect())
}

impl DiskHealthSource for WindowsDiskHealth {
    fn disk_health(&self) -> klyn_platform::Result<Vec<DiskHealthInfo>> {
        // O WMI exige COM no thread; roda numa thread própria.
        std::thread::spawn(collect)
            .join()
            .map_err(|_| PlatformError::Os("falha interna ao consultar os discos".into()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_windows_codes() {
        assert_eq!(media_type(Some(4)).as_deref(), Some("SSD"));
        assert_eq!(media_type(Some(0)), None);
        assert_eq!(bus_type(Some(17)).as_deref(), Some("NVMe"));
        assert_eq!(health(Some(0)), DiskHealthState::Healthy);
        assert_eq!(health(Some(2)), DiskHealthState::Unhealthy);
        assert_eq!(health(Some(5)), DiskHealthState::Unknown);
        assert_eq!(health(None), DiskHealthState::Unknown);
    }
}

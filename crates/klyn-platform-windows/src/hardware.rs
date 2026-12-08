//! Descrição do equipamento via WMI/CIM. Consultas somente leitura, com cache (o hardware muda
//! raramente e o WMI é lento).

use klyn_platform::model::{CpuHardware, DiskHardware, GpuHardware, HardwareInfo, MemoryModule};
use klyn_platform::{HardwareSource, PlatformError};
use serde::Deserialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use wmi::WMIConnection;

const CACHE_TTL: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
pub struct WindowsHardware {
    cache: Mutex<Option<(Instant, HardwareInfo)>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Processor {
    name: Option<String>,
    number_of_cores: Option<u32>,
    number_of_logical_processors: Option<u32>,
    max_clock_speed: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VideoController {
    name: Option<String>,
    driver_version: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PhysicalMemory {
    capacity: Option<u64>,
    speed: Option<u32>,
    configured_clock_speed: Option<u32>,
    device_locator: Option<String>,
    manufacturer: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PhysicalMemoryArray {
    memory_devices: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DiskDrive {
    model: Option<String>,
    size: Option<u64>,
    media_type: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BaseBoard {
    manufacturer: Option<String>,
    product: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Bios {
    #[serde(rename = "SMBIOSBIOSVersion")]
    version: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OperatingSystem {
    caption: Option<String>,
    version: Option<String>,
}

fn clean(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

fn query<T: for<'de> Deserialize<'de>>(wmi: &WMIConnection, class: &str, props: &str) -> Vec<T> {
    // Uma consulta que falha vira lista vazia: o campo fica ausente, nunca inventado.
    wmi.raw_query(format!("SELECT {props} FROM {class}"))
        .unwrap_or_default()
}

fn collect() -> Result<HardwareInfo, PlatformError> {
    let _lock = crate::com::lock();
    let wmi = WMIConnection::new()
        .map_err(|e| PlatformError::Os(format!("não foi possível abrir o WMI: {e}")))?;

    let cpus = query::<Processor>(
        &wmi,
        "Win32_Processor",
        "Name, NumberOfCores, NumberOfLogicalProcessors, MaxClockSpeed",
    )
    .into_iter()
    .filter_map(|p| {
        Some(CpuHardware {
            name: clean(p.name)?,
            physical_cores: p.number_of_cores,
            logical_processors: p.number_of_logical_processors,
            max_clock_mhz: p.max_clock_speed,
        })
    })
    .collect();

    let gpus = query::<VideoController>(&wmi, "Win32_VideoController", "Name, DriverVersion")
        .into_iter()
        .filter_map(|g| {
            Some(GpuHardware {
                name: clean(g.name)?,
                driver_version: clean(g.driver_version),
            })
        })
        .collect();

    let memory_modules = query::<PhysicalMemory>(
        &wmi,
        "Win32_PhysicalMemory",
        "Capacity, Speed, ConfiguredClockSpeed, DeviceLocator, Manufacturer",
    )
    .into_iter()
    .filter_map(|m| {
        Some(MemoryModule {
            capacity_bytes: m.capacity?,
            speed_mhz: m.speed,
            configured_mhz: m.configured_clock_speed,
            locator: clean(m.device_locator),
            manufacturer: clean(m.manufacturer),
        })
    })
    .collect();

    // Um equipamento pode ter mais de uma matriz de memória; soma os slots de todas.
    let memory_slots = {
        let arrays =
            query::<PhysicalMemoryArray>(&wmi, "Win32_PhysicalMemoryArray", "MemoryDevices");
        let total: u32 = arrays.iter().filter_map(|a| a.memory_devices).sum();
        (total > 0).then_some(total)
    };

    let disks = query::<DiskDrive>(&wmi, "Win32_DiskDrive", "Model, Size, MediaType")
        .into_iter()
        .filter_map(|d| {
            Some(DiskHardware {
                model: clean(d.model)?,
                size_bytes: d.size,
                media_type: clean(d.media_type),
            })
        })
        .collect();

    let board = query::<BaseBoard>(&wmi, "Win32_BaseBoard", "Manufacturer, Product")
        .into_iter()
        .next();
    let bios = query::<Bios>(&wmi, "Win32_BIOS", "SMBIOSBIOSVersion")
        .into_iter()
        .next();
    let os = query::<OperatingSystem>(&wmi, "Win32_OperatingSystem", "Caption, Version")
        .into_iter()
        .next();

    Ok(HardwareInfo {
        cpus,
        gpus,
        memory_modules,
        memory_slots,
        disks,
        board_manufacturer: board.as_ref().and_then(|b| clean(b.manufacturer.clone())),
        board_product: board.and_then(|b| clean(b.product)),
        bios_version: bios.and_then(|b| clean(b.version)),
        os_caption: os.as_ref().and_then(|o| clean(o.caption.clone())),
        os_version: os.and_then(|o| clean(o.version)),
    })
}

impl HardwareSource for WindowsHardware {
    fn hardware(&self) -> klyn_platform::Result<HardwareInfo> {
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| PlatformError::Os("cache de hardware corrompido".into()))?;
        if let Some((at, info)) = cache.as_ref() {
            if at.elapsed() < CACHE_TTL {
                return Ok(info.clone());
            }
        }
        // O WMI exige COM no thread; rodamos numa thread própria para não depender do chamador.
        let info = std::thread::spawn(collect)
            .join()
            .map_err(|_| PlatformError::Os("falha interna ao consultar o WMI".into()))??;
        *cache = Some((Instant::now(), info.clone()));
        Ok(info)
    }
}

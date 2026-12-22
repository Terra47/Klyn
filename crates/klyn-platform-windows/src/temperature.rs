//! Temperaturas de CPU e GPU, somente leitura, em camadas. Cada fonte falha sozinha:
//! 1. NVML (nvml.dll do driver NVIDIA): GPU NVIDIA.
//! 2. Memória compartilhada de programas de sensores abertos pelo usuário: HWiNFO, MSI Afterburner
//!    e Core Temp.
//! 3. LibreHardwareMonitor / OpenHardwareMonitor (WMI), se estiverem abertos.
//! 4. Zona térmica do ACPI (contadores do Windows): aproximada, só como último recurso.
//!
//! O Klyn não instala nem embute nenhum driver de kernel: lê só o que já existe no computador.

use crate::tempparse::{parse_afterburner, parse_coretemp, parse_hwinfo};
use klyn_core::temperature::{Attempt, AttemptStatus, RawSensor, Scan, SensorSource};
use klyn_platform::TemperatureSource;
use serde::Deserialize;
use std::ffi::c_void;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, FreeLibrary, HANDLE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, VirtualQuery, FILE_MAP_READ,
    MEMORY_BASIC_INFORMATION,
};
use wmi::WMIConnection;

#[derive(Debug, Default)]
pub struct WindowsTemperature;

// ---------- NVML ----------

type NvmlInit = unsafe extern "C" fn() -> i32;
type NvmlShutdown = unsafe extern "C" fn() -> i32;
type NvmlCount = unsafe extern "C" fn(*mut u32) -> i32;
type NvmlHandle = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type NvmlName = unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32;
type NvmlTemp = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;

fn nvml() -> (Vec<RawSensor>, AttemptStatus) {
    // Só System32 ou a pasta oficial da NVIDIA, nunca a pasta atual (evita DLL plantada).
    let program_files =
        std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let nvsmi = format!(r"{program_files}\NVIDIA Corporation\NVSMI\nvml.dll");
    let wide: Vec<u16> = nvsmi.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: cadeias terminadas em zero; as flags restringem a busca a diretórios confiáveis.
    let lib = unsafe {
        LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).or_else(|_| {
            LoadLibraryExW(
                PCWSTR(wide.as_ptr()),
                None,
                LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        })
    };
    let Ok(lib) = lib else {
        return (Vec::new(), AttemptStatus::NotAvailable);
    };
    let result = (|| -> Result<Vec<RawSensor>, String> {
        macro_rules! sym {
            ($name:literal, $ty:ty) => {{
                // SAFETY: o nome é uma cadeia C estática; o tipo segue a assinatura da API NVML.
                let p = unsafe { GetProcAddress(lib, windows::core::s!($name)) }
                    .ok_or_else(|| format!("nvml.dll sem {}", $name))?;
                // SAFETY: assinatura conferida com nvml.h (retorno int, ponteiros de saída).
                unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(p) }
            }};
        }
        let init = sym!("nvmlInit_v2", NvmlInit);
        let shutdown = sym!("nvmlShutdown", NvmlShutdown);
        let count = sym!("nvmlDeviceGetCount_v2", NvmlCount);
        let handle = sym!("nvmlDeviceGetHandleByIndex_v2", NvmlHandle);
        let name = sym!("nvmlDeviceGetName", NvmlName);
        let temp = sym!("nvmlDeviceGetTemperature", NvmlTemp);
        // SAFETY: chamadas NVML com ponteiros de saída locais válidos; init/shutdown pareados.
        unsafe {
            let rc = init();
            if rc != 0 {
                return Err(format!("nvmlInit falhou (código {rc})"));
            }
            let mut out = Vec::new();
            let mut n = 0u32;
            if count(&mut n) == 0 {
                for i in 0..n.min(8) {
                    let mut h: *mut c_void = std::ptr::null_mut();
                    if handle(i, &mut h) != 0 || h.is_null() {
                        continue;
                    }
                    let mut t = 0u32;
                    // 0 = NVML_TEMPERATURE_GPU
                    if temp(h, 0, &mut t) != 0 {
                        continue;
                    }
                    let mut buf = [0u8; 96];
                    let label = if name(h, buf.as_mut_ptr(), buf.len() as u32) == 0 {
                        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                        String::from_utf8_lossy(&buf[..end]).into_owned()
                    } else {
                        "NVIDIA GPU".into()
                    };
                    out.push(RawSensor {
                        source: SensorSource::Nvml,
                        label: "GPU Temperature".into(),
                        parent: label,
                        celsius: f64::from(t),
                    });
                }
            }
            shutdown();
            Ok(out)
        }
    })();
    // SAFETY: a biblioteca foi carregada acima e nenhum ponteiro dela é usado depois.
    let _ = unsafe { FreeLibrary(lib) };
    match result {
        Ok(v) if v.is_empty() => (v, AttemptStatus::NotAvailable),
        Ok(v) => {
            let n = v.len();
            (v, AttemptStatus::Read(n))
        }
        Err(e) => (Vec::new(), AttemptStatus::Failed(e)),
    }
}

// ---------- HWiNFO ----------

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: handle aberto por OpenFileMappingW, fechado só aqui.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Copia o conteúdo de uma memória compartilhada pública de outro programa (somente leitura).
/// `Ok(None)`: o objeto não existe, ou seja, o programa não está aberto.
fn read_mapping(names: &[PCWSTR]) -> Result<Option<Vec<u8>>, String> {
    read_mapping_max(names, 4 * 1024 * 1024)
}

/// Como `read_mapping`, copiando no máximo `max` bytes do começo do objeto.
pub(crate) fn read_mapping_max(names: &[PCWSTR], max: usize) -> Result<Option<Vec<u8>>, String> {
    let mapping = names
        .iter()
        // SAFETY: nomes estáticos terminados em zero.
        .find_map(|n| unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, *n) }.ok());
    let Some(mapping) = mapping else {
        return Ok(None);
    };
    let mapping = Handle(mapping);
    // SAFETY: mapeamento somente leitura de um objeto aberto; desfeito logo abaixo.
    let view = unsafe { MapViewOfFile(mapping.0, FILE_MAP_READ, 0, 0, 0) };
    if view.Value.is_null() {
        return Err("não foi possível mapear a memória compartilhada".into());
    }
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: `info` é uma saída válida e `view` aponta para a região mapeada.
    let got = unsafe {
        VirtualQuery(
            Some(view.Value),
            &mut info,
            std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    let size = if got == 0 {
        0
    } else {
        info.RegionSize.min(max)
    };
    // SAFETY: a região de `size` bytes está mapeada e legível até o UnmapViewOfFile; é copiada
    // antes de desfazer o mapeamento e o outro programa nunca é escrito.
    let bytes = unsafe { std::slice::from_raw_parts(view.Value as *const u8, size) }.to_vec();
    // SAFETY: `view` veio de MapViewOfFile e a cópia acima não depende mais dele.
    let _ = unsafe {
        UnmapViewOfFile(windows::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS {
            Value: view.Value,
        })
    };
    Ok(Some(bytes))
}

type Parser = fn(&[u8]) -> Result<Vec<RawSensor>, String>;

fn shared_memory(names: &[PCWSTR], parse: Parser) -> (Vec<RawSensor>, AttemptStatus) {
    match read_mapping(names) {
        Ok(None) => (Vec::new(), AttemptStatus::NotAvailable),
        Err(e) => (Vec::new(), AttemptStatus::Failed(e)),
        Ok(Some(bytes)) => match parse(&bytes) {
            Ok(v) if v.is_empty() => (v, AttemptStatus::NotAvailable),
            Ok(v) => {
                let n = v.len();
                (v, AttemptStatus::Read(n))
            }
            Err(e) => (Vec::new(), AttemptStatus::Failed(e)),
        },
    }
}

/// Passado este tempo sem coleta nova, o HWiNFO é tratado como parado.
const HWINFO_MAX_AGE_S: i64 = 20;

fn parse_hwinfo_fresh(b: &[u8]) -> Result<Vec<RawSensor>, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    if crate::tempparse::hwinfo_is_stale(b, now, HWINFO_MAX_AGE_S) {
        return Err(
            "o HWiNFO parou de atualizar os sensores (pausado, travado ou o limite da versão gratuita acabou); reinicie o HWiNFO".into(),
        );
    }
    parse_hwinfo(b)
}

fn hwinfo() -> (Vec<RawSensor>, AttemptStatus) {
    shared_memory(
        &[w!("Global\\HWiNFO_SENS_SM2"), w!("HWiNFO_SENS_SM2")],
        parse_hwinfo_fresh,
    )
}

fn afterburner() -> (Vec<RawSensor>, AttemptStatus) {
    shared_memory(
        &[w!("Global\\MAHMSharedMemory"), w!("MAHMSharedMemory")],
        parse_afterburner,
    )
}

fn core_temp() -> (Vec<RawSensor>, AttemptStatus) {
    shared_memory(
        &[
            w!("Global\\CoreTempMappingObjectEx"),
            w!("CoreTempMappingObjectEx"),
        ],
        parse_coretemp,
    )
}

// ---------- LibreHardwareMonitor / OpenHardwareMonitor (WMI) ----------

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MonitorSensor {
    name: Option<String>,
    identifier: Option<String>,
    value: Option<f32>,
}

fn monitor(namespace: &str, source: SensorSource) -> (Vec<RawSensor>, AttemptStatus) {
    // Namespace ausente = o programa não está aberto (ou nunca rodou): não é erro.
    let Ok(wmi) = WMIConnection::with_namespace_path(namespace) else {
        return (Vec::new(), AttemptStatus::NotAvailable);
    };
    let rows: Result<Vec<MonitorSensor>, _> =
        wmi.raw_query("SELECT Name, Identifier, Value FROM Sensor WHERE SensorType='Temperature'");
    match rows {
        Ok(rows) => {
            let v: Vec<RawSensor> = rows
                .into_iter()
                .filter_map(|r| {
                    Some(RawSensor {
                        source,
                        label: r.name?,
                        parent: r.identifier.unwrap_or_default(),
                        celsius: f64::from(r.value?),
                    })
                })
                .collect();
            if v.is_empty() {
                (v, AttemptStatus::NotAvailable)
            } else {
                let n = v.len();
                (v, AttemptStatus::Read(n))
            }
        }
        Err(_) => (Vec::new(), AttemptStatus::NotAvailable),
    }
}

// ---------- Zona térmica do Windows ----------

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PerfZone {
    name: Option<String>,
    temperature: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AcpiZone {
    instance_name: Option<String>,
    current_temperature: Option<u32>,
}

fn thermal_zones() -> (Vec<RawSensor>, AttemptStatus) {
    let mut out = Vec::new();
    let mut failure = None;
    match WMIConnection::new() {
        Ok(wmi) => {
            let rows: Result<Vec<PerfZone>, _> = wmi.raw_query(
                "SELECT Name, Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation",
            );
            if let Ok(rows) = rows {
                for r in rows {
                    // Kelvin inteiro.
                    if let Some(k) = r.temperature {
                        out.push(RawSensor {
                            source: SensorSource::AcpiThermalZone,
                            label: r.name.unwrap_or_else(|| "Zona térmica".into()),
                            parent: String::new(),
                            celsius: f64::from(k) - 273.15,
                        });
                    }
                }
            }
        }
        Err(e) => failure = Some(format!("WMI indisponível: {e}")),
    }
    if out.is_empty() {
        // MSAcpi costuma exigir administrador; sem ele, apenas não há leitura.
        if let Ok(wmi) = WMIConnection::with_namespace_path(r"ROOT\WMI") {
            let rows: Result<Vec<AcpiZone>, _> = wmi.raw_query(
                "SELECT InstanceName, CurrentTemperature FROM MSAcpi_ThermalZoneTemperature",
            );
            if let Ok(rows) = rows {
                for r in rows {
                    // Décimos de Kelvin.
                    if let Some(t) = r.current_temperature {
                        out.push(RawSensor {
                            source: SensorSource::AcpiThermalZone,
                            label: r.instance_name.unwrap_or_else(|| "Zona térmica".into()),
                            parent: String::new(),
                            celsius: f64::from(t) / 10.0 - 273.15,
                        });
                    }
                }
            }
        }
    }
    if out.is_empty() {
        match failure {
            Some(e) => (out, AttemptStatus::Failed(e)),
            None => (out, AttemptStatus::NotAvailable),
        }
    } else {
        let n = out.len();
        (out, AttemptStatus::Read(n))
    }
}

/// Lê primeiro as fontes rápidas (driver NVIDIA e memória compartilhada). As que passam pelo WMI
/// só são consultadas se ainda faltar uma leitura de CPU ou de GPU, para não gastar centenas de
/// milissegundos a cada atualização quando já há uma fonte melhor respondendo.
fn collect() -> Scan {
    use klyn_core::temperature::{pick_cpu, pick_gpu};
    let _lock = crate::com::lock();
    let mut scan = Scan::default();
    let add = |scan: &mut Scan, source, (sensors, status): (Vec<RawSensor>, AttemptStatus)| {
        scan.sensors.extend(sensors);
        scan.attempts.push(Attempt { source, status });
    };
    add(&mut scan, SensorSource::Nvml, nvml());
    add(&mut scan, SensorSource::HwInfo, hwinfo());
    add(&mut scan, SensorSource::MsiAfterburner, afterburner());
    add(&mut scan, SensorSource::CoreTemp, core_temp());
    let cpu_ok = pick_cpu(&scan.sensors).is_some();
    let gpu_ok = pick_gpu(&scan.sensors).is_some();
    if !(cpu_ok && gpu_ok) {
        add(
            &mut scan,
            SensorSource::LibreHardwareMonitor,
            monitor(
                r"ROOT\LibreHardwareMonitor",
                SensorSource::LibreHardwareMonitor,
            ),
        );
        add(
            &mut scan,
            SensorSource::OpenHardwareMonitor,
            monitor(
                r"ROOT\OpenHardwareMonitor",
                SensorSource::OpenHardwareMonitor,
            ),
        );
        if pick_cpu(&scan.sensors).is_none() {
            add(&mut scan, SensorSource::AcpiThermalZone, thermal_zones());
        }
    }
    scan
}

impl TemperatureSource for WindowsTemperature {
    fn scan(&self) -> Scan {
        // O WMI exige COM no próprio thread; a varredura roda num thread curto.
        std::thread::spawn(collect).join().unwrap_or_default()
    }
}

//! Leitores de `/proc` e `/sys` que alimentam as portas de leitura do Klyn no Linux.
//!
//! Todos recebem a raiz do sistema de arquivos (`/` em produção), o que permite testar com uma
//! árvore falsa em qualquer máquina. O que o sistema não informa vira `Unavailable`, nunca zero.

use klyn_core::temperature::{Attempt, AttemptStatus, RawSensor, Scan, SensorSource};
use klyn_platform::model::{
    Access, BatteryInfo, CpuHardware, DiskHardware, DiskHealthInfo, DiskHealthState, GpuHardware,
    GpuUsage, HardwareInfo, MemoryDetail,
};
use klyn_platform::{
    BatterySource, DiskHealthSource, GpuSource, HardwareSource, MemoryDetailSource, PlatformError,
    TemperatureSource,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

fn text(root: &Path, rel: &str) -> Option<String> {
    let s = fs::read_to_string(root.join(rel.trim_start_matches('/'))).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn number(root: &Path, rel: &str) -> Option<u64> {
    text(root, rel)?.parse().ok()
}

fn signed(root: &Path, rel: &str) -> Option<i64> {
    text(root, rel)?.parse().ok()
}

/// Nomes de entradas de uma pasta, em ordem.
fn entries(root: &Path, rel: &str) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(root.join(rel.trim_start_matches('/')))
        .map(|d| {
            d.flatten()
                .filter_map(|e| e.file_name().to_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Valor em kB de uma chave de `/proc/meminfo`, em bytes.
pub fn meminfo_bytes(meminfo: &str, key: &str) -> Option<u64> {
    let line = meminfo.lines().find(|l| l.split(':').next() == Some(key))?;
    line.split_whitespace()
        .nth(1)?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

fn unavailable<T>(reason: &str) -> Access<T> {
    Access::Unavailable {
        reason: reason.into(),
    }
}

// ---------------------------------------------------------------- memória

pub fn memory_detail(root: &Path) -> Result<MemoryDetail, PlatformError> {
    let mi = text(root, "proc/meminfo")
        .ok_or_else(|| PlatformError::Os("não foi possível ler /proc/meminfo".into()))?;
    let get = |k: &str| meminfo_bytes(&mi, k);
    let total = get("MemTotal")
        .ok_or_else(|| PlatformError::Os("formato inesperado em /proc/meminfo".into()))?;
    let available = get("MemAvailable").unwrap_or(0);
    let cached = get("Cached")
        .unwrap_or(0)
        .saturating_add(get("Buffers").unwrap_or(0));
    let cached = cached.saturating_add(get("SReclaimable").unwrap_or(0));
    let swap_total = get("SwapTotal").unwrap_or(0);
    Ok(MemoryDetail {
        physical_total_bytes: total,
        available_bytes: available,
        commit_total_bytes: get("Committed_AS").unwrap_or(0),
        // O kernel só impõe o limite de promessa no modo estrito; fora dele, RAM + swap é o
        // equivalente mais próximo e é assim que o Klyn o apresenta.
        commit_limit_bytes: get("CommitLimit").unwrap_or(total.saturating_add(swap_total)),
        // O Linux não guarda o pico de memória prometida.
        commit_peak_bytes: None,
        system_cache_bytes: cached,
        kernel_paged_bytes: get("Slab").unwrap_or(0),
        kernel_nonpaged_bytes: get("KernelStack")
            .unwrap_or(0)
            .saturating_add(get("PageTables").unwrap_or(0)),
        standby_bytes: get("Inactive(file)")
            .map(Access::Available)
            .unwrap_or_else(|| unavailable("o kernel não informa memória inativa de arquivos")),
        modified_bytes: get("Dirty")
            .map(Access::Available)
            .unwrap_or_else(|| unavailable("o kernel não informa páginas sujas")),
        free_bytes: get("MemFree")
            .map(Access::Available)
            .unwrap_or_else(|| unavailable("o kernel não informa memória livre")),
        compressed_bytes: zswap_bytes(root),
        pages_input_per_sec: unavailable("o kernel não expôs /proc/vmstat"),
        source: "/proc/meminfo".into(),
    })
}

/// Memória guardada em zswap (comprimida), quando o módulo está ativo e expõe o contador.
fn zswap_bytes(root: &Path) -> Access<u64> {
    match number(root, "sys/kernel/debug/zswap/pool_total_size") {
        Some(v) => Access::Available(v),
        None => unavailable("zswap desligado ou sem permissão para ler o contador"),
    }
}

/// Páginas lidas do disco (paginação de entrada), do `/proc/vmstat`: `pswpin`.
pub fn vmstat_pswpin(vmstat: &str) -> Option<u64> {
    vmstat
        .lines()
        .find_map(|l| l.strip_prefix("pswpin "))?
        .trim()
        .parse()
        .ok()
}

#[derive(Debug, Default)]
pub struct LinuxMemoryDetail;

impl MemoryDetailSource for LinuxMemoryDetail {
    fn memory_detail(&self) -> Result<MemoryDetail, PlatformError> {
        let mut d = memory_detail(Path::new("/"))?;
        // A fonte é recriada a cada leitura, então a taxa sai de duas amostras próprias com uma
        // janela curta (como no Windows), e o /proc/vmstat só mede o que entrou da área de troca.
        let read = || {
            fs::read_to_string("/proc/vmstat")
                .ok()
                .and_then(|s| vmstat_pswpin(&s))
        };
        if let Some(p0) = read() {
            let t0 = std::time::Instant::now();
            std::thread::sleep(std::time::Duration::from_millis(300));
            if let Some(p1) = read() {
                let secs = t0.elapsed().as_secs_f64();
                if secs > 0.0 && p1 >= p0 {
                    d.pages_input_per_sec = Access::Available((p1 - p0) as f64 / secs);
                }
            }
        }
        Ok(d)
    }
}

// ---------------------------------------------------------------- bateria

pub fn battery(root: &Path) -> Option<BatteryInfo> {
    let base = "sys/class/power_supply";
    let name = entries(root, base).into_iter().find(|n| {
        text(root, &format!("{base}/{n}/type")).is_some_and(|t| t == "Battery")
            && text(root, &format!("{base}/{n}/scope")).is_none_or(|s| s != "Device")
    })?;
    let p = |f: &str| format!("{base}/{name}/{f}");
    // Algumas baterias informam energia (µWh), outras carga (µAh): só a energia vira mWh.
    let mwh = |energy: &str| number(root, &p(energy)).map(|v| v / 1000);
    let status = text(root, &p("status")).unwrap_or_default();
    Some(BatteryInfo {
        charge_percent: number(root, &p("capacity")).map(|v| v.min(100) as u32),
        // Sem o arquivo `status` a carga ainda vale; só o estado de carregamento fica desconhecido.
        charging: match status.as_str() {
            "Charging" => Some(true),
            "Discharging" | "Not charging" => Some(false),
            _ => None,
        },
        design_mwh: mwh("energy_full_design"),
        full_charge_mwh: mwh("energy_full"),
        cycle_count: number(root, &p("cycle_count"))
            .filter(|c| *c > 0)
            .map(|c| c as u32),
    })
}

#[derive(Debug, Default)]
pub struct LinuxBattery;

impl BatterySource for LinuxBattery {
    fn battery(&self) -> Result<Option<BatteryInfo>, PlatformError> {
        Ok(battery(Path::new("/")))
    }
}

// ------------------------------------------------------------ temperaturas

fn hwmon_sensors(root: &Path) -> Vec<RawSensor> {
    let base = "sys/class/hwmon";
    let mut out = Vec::new();
    for dev in entries(root, base) {
        let dir = format!("{base}/{dev}");
        let chip = text(root, &format!("{dir}/name")).unwrap_or_default();
        // Controladores de disco têm leitura própria na tela Discos, não entram na CPU/GPU.
        if matches!(chip.as_str(), "nvme" | "drivetemp") {
            continue;
        }
        let parent = match chip.as_str() {
            "coretemp" | "k10temp" | "zenpower" | "cpu_thermal" => "CPU".to_owned(),
            "amdgpu" | "nouveau" | "radeon" | "i915" | "xe" => "GPU".to_owned(),
            other => other.to_owned(),
        };
        for f in entries(root, &dir) {
            let Some(idx) = f
                .strip_prefix("temp")
                .and_then(|r| r.strip_suffix("_input"))
            else {
                continue;
            };
            let Some(milli) = signed(root, &format!("{dir}/{f}")) else {
                continue;
            };
            let label = text(root, &format!("{dir}/temp{idx}_label"))
                .unwrap_or_else(|| format!("{chip} temp{idx}"));
            out.push(RawSensor {
                source: SensorSource::Hwmon,
                label,
                parent: parent.clone(),
                celsius: milli as f64 / 1000.0,
            });
        }
    }
    out
}

fn thermal_zones(root: &Path) -> Vec<RawSensor> {
    let base = "sys/class/thermal";
    entries(root, base)
        .into_iter()
        .filter(|n| n.starts_with("thermal_zone"))
        .filter_map(|n| {
            let kind = text(root, &format!("{base}/{n}/type"))?;
            let milli = signed(root, &format!("{base}/{n}/temp"))?;
            Some(RawSensor {
                source: SensorSource::AcpiThermalZone,
                label: kind.clone(),
                // Nome do tipo (x86_pkg_temp, acpitz...): a regra de escolha reconhece "cpu"/"gpu".
                parent: if kind == "x86_pkg_temp" {
                    "CPU".into()
                } else {
                    kind
                },
                celsius: milli as f64 / 1000.0,
            })
        })
        .collect()
}

/// Saída de `nvidia-smi --query-gpu=temperature.gpu,name --format=csv,noheader,nounits`.
pub fn parse_nvidia_temps(out: &str) -> Vec<RawSensor> {
    out.lines()
        .filter_map(|l| {
            let (t, name) = l.split_once(',')?;
            Some(RawSensor {
                source: SensorSource::Nvml,
                label: name.trim().to_owned(),
                parent: "GPU".into(),
                celsius: t.trim().parse().ok()?,
            })
        })
        .collect()
}

pub fn scan_temperatures(root: &Path, nvidia: Option<Vec<RawSensor>>) -> Scan {
    let mut scan = Scan::default();
    let mut add = |source, sensors: Vec<RawSensor>, absent: bool| {
        let status = if !sensors.is_empty() {
            AttemptStatus::Read(sensors.len())
        } else if absent {
            AttemptStatus::NotAvailable
        } else {
            AttemptStatus::Failed("sem sensores".into())
        };
        scan.sensors.extend(sensors);
        scan.attempts.push(Attempt { source, status });
    };
    if let Some(n) = nvidia {
        add(SensorSource::Nvml, n, false);
    } else {
        add(SensorSource::Nvml, Vec::new(), true);
    }
    add(SensorSource::Hwmon, hwmon_sensors(root), true);
    add(SensorSource::AcpiThermalZone, thermal_zones(root), true);
    scan
}

#[derive(Debug, Default)]
pub struct LinuxTemperature;

impl TemperatureSource for LinuxTemperature {
    fn scan(&self) -> Scan {
        scan_temperatures(
            Path::new("/"),
            nvidia_query("temperature.gpu,name").map(|o| parse_nvidia_temps(&o)),
        )
    }
}

/// `nvidia-smi` já instalado com o driver do usuário: modo usuário, caminho fixo e só leitura.
/// Sem o programa, devolve `None`.
fn nvidia_query(fields: &str) -> Option<String> {
    let exe = [
        "/usr/bin/nvidia-smi",
        "/usr/local/bin/nvidia-smi",
        "/bin/nvidia-smi",
    ]
    .into_iter()
    .find(|p| Path::new(p).is_file())?;
    let out = Command::new(exe)
        .arg(format!("--query-gpu={fields}"))
        .args(["--format=csv,noheader,nounits"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

// -------------------------------------------------------------------- GPU

fn gpu_cards(root: &Path) -> Vec<String> {
    entries(root, "sys/class/drm")
        .into_iter()
        .filter(|n| n.starts_with("card") && n[4..].chars().all(|c| c.is_ascii_digit()))
        .collect()
}

fn vendor_name(id: &str) -> &'static str {
    match id {
        "0x10de" => "NVIDIA",
        "0x1002" => "AMD",
        "0x8086" => "Intel",
        "0x1af4" => "Virtio",
        "0x15ad" => "VMware",
        _ => "GPU",
    }
}

pub fn parse_nvidia_usage(out: &str) -> Option<(f64, u64)> {
    let l = out.lines().next()?;
    let mut it = l.split(',');
    let util: f64 = it.next()?.trim().parse().ok()?;
    let mib: u64 = it.next()?.trim().parse().ok()?;
    Some((util.clamp(0.0, 100.0), mib.checked_mul(1024 * 1024)?))
}

pub fn gpu_usage(root: &Path, nvidia: Option<String>) -> GpuUsage {
    if let Some((u, b)) = nvidia.as_deref().and_then(parse_nvidia_usage) {
        return GpuUsage {
            utilization_percent: Access::Available(u),
            dedicated_memory_used_bytes: Access::Available(b),
            source: "nvidia-smi".into(),
        };
    }
    for card in gpu_cards(root) {
        let dev = format!("sys/class/drm/{card}/device");
        if let Some(busy) = number(root, &format!("{dev}/gpu_busy_percent")) {
            return GpuUsage {
                utilization_percent: Access::Available((busy as f64).clamp(0.0, 100.0)),
                dedicated_memory_used_bytes: number(root, &format!("{dev}/mem_info_vram_used"))
                    .map(Access::Available)
                    .unwrap_or_else(|| unavailable("o driver não informa VRAM usada")),
                source: format!("/sys/class/drm/{card}/device"),
            };
        }
    }
    GpuUsage {
        utilization_percent: unavailable(
            "o driver desta GPU não expõe o uso em modo usuário (disponível em NVIDIA com nvidia-smi e AMD com amdgpu)",
        ),
        dedicated_memory_used_bytes: unavailable("sem leitura de memória de vídeo"),
        source: "sysfs".into(),
    }
}

#[derive(Debug, Default)]
pub struct LinuxGpu;

impl GpuSource for LinuxGpu {
    fn gpu_usage(&self) -> Result<GpuUsage, PlatformError> {
        Ok(gpu_usage(
            Path::new("/"),
            nvidia_query("utilization.gpu,memory.used"),
        ))
    }
}

// ------------------------------------------------------------- equipamento

pub fn parse_cpuinfo(cpuinfo: &str, max_mhz: Option<u32>) -> Vec<CpuHardware> {
    struct Socket {
        name: String,
        id: String,
        cores: BTreeSet<String>,
        logical: u32,
        reported_cores: Option<u32>,
    }
    let mut sockets: Vec<Socket> = Vec::new();
    for block in cpuinfo.split("\n\n") {
        let field = |k: &str| {
            block.lines().find_map(|l| {
                let (key, v) = l.split_once(':')?;
                (key.trim() == k).then(|| v.trim().to_owned())
            })
        };
        let Some(name) = field("model name")
            .or_else(|| field("Model"))
            .or_else(|| field("Hardware"))
        else {
            continue;
        };
        let id = field("physical id").unwrap_or_else(|| "0".into());
        let core = field("core id")
            .or_else(|| field("processor"))
            .unwrap_or_default();
        let reported = field("cpu cores").and_then(|c| c.parse().ok());
        if let Some(sock) = sockets.iter_mut().find(|x| x.id == id) {
            sock.cores.insert(core);
            sock.logical += 1;
        } else {
            sockets.push(Socket {
                name,
                id,
                cores: BTreeSet::from([core]),
                logical: 1,
                reported_cores: reported,
            });
        }
    }
    sockets
        .into_iter()
        .map(|x| CpuHardware {
            name: x.name,
            physical_cores: x.reported_cores.or(Some(x.cores.len() as u32)),
            logical_processors: Some(x.logical),
            max_clock_mhz: max_mhz,
        })
        .collect()
}

fn os_release(root: &Path) -> (Option<String>, Option<String>) {
    let Some(t) = text(root, "etc/os-release").or_else(|| text(root, "usr/lib/os-release")) else {
        return (None, None);
    };
    let get = |k: &str| {
        t.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .map(|v| v.trim().trim_matches('"').to_owned())
    };
    (
        get("PRETTY_NAME").or_else(|| get("NAME")),
        get("VERSION_ID").or_else(|| get("BUILD_ID")),
    )
}

fn block_disks(root: &Path) -> Vec<DiskHardware> {
    block_disks_named(root)
        .into_iter()
        .map(|(_, d)| d)
        .collect()
}

fn block_disks_named(root: &Path) -> Vec<(String, DiskHardware)> {
    entries(root, "sys/block")
        .into_iter()
        .filter(|n| {
            !["loop", "ram", "zram", "dm-", "md", "sr", "fd", "nbd"]
                .iter()
                .any(|p| n.starts_with(p))
                // Partições internas de eMMC (boot0, boot1, rpmb) não são discos da pessoa.
                && !(n.starts_with("mmcblk") && (n.contains("boot") || n.ends_with("rpmb")))
        })
        .filter_map(|n| {
            let sectors = number(root, &format!("sys/block/{n}/size"))?;
            let model = text(root, &format!("sys/block/{n}/device/model"))
                .or_else(|| text(root, &format!("sys/block/{n}/device/name")))
                .unwrap_or_else(|| n.clone());
            let media = if n.starts_with("nvme") {
                Some("NVMe".to_owned())
            } else {
                number(root, &format!("sys/block/{n}/queue/rotational"))
                    .map(|r| if r == 1 { "HDD" } else { "SSD" }.to_owned())
            };
            Some((
                n,
                DiskHardware {
                    model,
                    size_bytes: sectors.checked_mul(512),
                    media_type: media,
                },
            ))
        })
        .collect()
}

fn gpus_hardware(root: &Path, nvidia_names: &[String]) -> Vec<GpuHardware> {
    let mut out = Vec::new();
    let mut nvidia_used = 0;
    for card in gpu_cards(root) {
        let dev = format!("sys/class/drm/{card}/device");
        let Some(vendor) = text(root, &format!("{dev}/vendor")) else {
            continue;
        };
        let device = text(root, &format!("{dev}/device")).unwrap_or_default();
        let name = match (vendor.as_str(), nvidia_names.get(nvidia_used)) {
            ("0x10de", Some(n)) => {
                nvidia_used += 1;
                n.clone()
            }
            _ => format!("{} ({})", vendor_name(&vendor), device),
        };
        let driver = fs::read_link(root.join(format!("{dev}/driver")))
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        out.push(GpuHardware {
            name,
            driver_version: driver,
        });
    }
    out
}

pub fn hardware(root: &Path, nvidia_names: &[String]) -> HardwareInfo {
    let cpuinfo = text(root, "proc/cpuinfo").unwrap_or_default();
    let max_mhz = number(root, "sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .map(|k| (k / 1000) as u32);
    let dmi = |f: &str| text(root, &format!("sys/devices/virtual/dmi/id/{f}"));
    let (os_caption, os_version) = os_release(root);
    HardwareInfo {
        cpus: parse_cpuinfo(&cpuinfo, max_mhz),
        gpus: gpus_hardware(root, nvidia_names),
        // Os pentes de memória só aparecem com root (dmidecode); o Klyn não pede isso só para ler.
        memory_modules: Vec::new(),
        memory_slots: None,
        disks: block_disks(root),
        board_manufacturer: dmi("board_vendor"),
        board_product: dmi("board_name"),
        bios_version: dmi("bios_version"),
        os_caption,
        os_version,
    }
}

#[derive(Debug, Default)]
pub struct LinuxHardware {
    cache: OnceLock<HardwareInfo>,
}

impl HardwareSource for LinuxHardware {
    fn hardware(&self) -> Result<HardwareInfo, PlatformError> {
        Ok(self
            .cache
            .get_or_init(|| {
                let names: Vec<String> = nvidia_query("name")
                    .map(|o| o.lines().map(|l| l.trim().to_owned()).collect())
                    .unwrap_or_default();
                hardware(Path::new("/"), &names)
            })
            .clone())
    }
}

// ------------------------------------------------------------ saúde dos discos

/// Discos com o que o sistema entrega sem privilégio (temperatura pelo hwmon). A tabela SMART
/// fica para o `smartctl`, lido à parte.
pub fn disk_health(root: &Path) -> Vec<DiskHealthInfo> {
    block_disks_named(root)
        .into_iter()
        .map(|(name, d)| {
            let temp = disk_temperature(root, &name);
            DiskHealthInfo {
                name: d.model,
                device: Some(name.clone()),
                media_type: d.media_type,
                bus_type: Some(
                    if name.starts_with("nvme") {
                        "NVMe"
                    } else {
                        "SATA/SCSI"
                    }
                    .into(),
                ),
                size_bytes: d.size_bytes,
                health: DiskHealthState::Unknown,
                temperature_c: temp,
                wear_percent: None,
                power_on_hours: None,
                read_errors: None,
                write_errors: None,
                predict_failure: None,
                smart: Vec::new(),
                smart_note: Some("needsAdmin".into()),
            }
        })
        .collect()
}

fn disk_temperature(root: &Path, block: &str) -> Option<u32> {
    // O NVMe expõe o hwmon direto na pasta do controlador (`device/hwmonN`); o `drivetemp` do
    // SATA, em `device/hwmon/hwmonN`.
    for sub in ["device", "device/device"] {
        let mut dirs: Vec<String> = Vec::new();
        let base = format!("sys/block/{block}/{sub}");
        dirs.extend(
            entries(root, &base)
                .into_iter()
                .filter(|e| e.starts_with("hwmon"))
                .map(|h| format!("{base}/{h}")),
        );
        dirs.extend(
            entries(root, &format!("{base}/hwmon"))
                .into_iter()
                .map(|h| format!("{base}/hwmon/{h}")),
        );
        for d in dirs {
            if let Some(m) = signed(root, &format!("{d}/temp1_input")) {
                let c = m as f64 / 1000.0;
                if klyn_core::temperature::plausible(c) {
                    return Some(c.round() as u32);
                }
            }
        }
    }
    None
}

#[derive(Debug, Default)]
pub struct LinuxDiskHealth;

impl DiskHealthSource for LinuxDiskHealth {
    fn disk_health(&self) -> Result<Vec<DiskHealthInfo>, PlatformError> {
        let mut disks = disk_health(Path::new("/"));
        for d in &mut disks {
            crate::smart::read_plain(d);
        }
        Ok(disks)
    }

    fn disk_health_privileged(&self) -> Result<Vec<DiskHealthInfo>, PlatformError> {
        let mut disks = disk_health(Path::new("/"));
        crate::smart::read_privileged(&mut disks)?;
        Ok(disks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    static N: AtomicU32 = AtomicU32::new(0);

    /// Árvore falsa de `/proc` e `/sys` numa pasta temporária própria do teste.
    struct Fake(PathBuf);
    impl Fake {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "klyn-fake-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&p).expect("tmp");
            Self(p)
        }
        fn put(&self, rel: &str, body: &str) {
            let f = self.0.join(rel);
            fs::create_dir_all(f.parent().expect("parent")).expect("mkdir");
            fs::write(f, body).expect("write");
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn memory_detail_reads_meminfo_and_marks_missing() {
        let f = Fake::new();
        f.put(
            "proc/meminfo",
            "MemTotal: 16000000 kB\nMemFree: 2000000 kB\nMemAvailable: 9000000 kB\nBuffers: 100 kB\nCached: 5000000 kB\nSlab: 300 kB\nCommitted_AS: 8000000 kB\nCommitLimit: 12000000 kB\nDirty: 40 kB\nInactive(file): 1000 kB\n",
        );
        let d = memory_detail(&f.0).expect("detail");
        assert_eq!(d.physical_total_bytes, 16_000_000 * 1024);
        assert_eq!(d.commit_peak_bytes, None);
        assert_eq!(d.free_bytes, Access::Available(2_000_000 * 1024));
        assert!(matches!(d.compressed_bytes, Access::Unavailable { .. }));
        assert_eq!(d.commit_limit_bytes, 12_000_000 * 1024);
    }

    #[test]
    fn battery_absent_is_none_and_present_is_read() {
        let f = Fake::new();
        assert!(battery(&f.0).is_none());
        f.put("sys/class/power_supply/AC/type", "Mains");
        f.put("sys/class/power_supply/BAT0/type", "Battery");
        f.put("sys/class/power_supply/BAT0/capacity", "87");
        f.put("sys/class/power_supply/BAT0/status", "Charging");
        f.put("sys/class/power_supply/BAT0/energy_full", "40000000");
        f.put("sys/class/power_supply/BAT0/energy_full_design", "50000000");
        f.put("sys/class/power_supply/BAT0/cycle_count", "0");
        let b = battery(&f.0).expect("bat");
        assert_eq!(b.charge_percent, Some(87));
        assert_eq!(b.charging, Some(true));
        assert_eq!(b.full_charge_mwh, Some(40_000));
        assert_eq!(b.cycle_count, None);
    }

    #[test]
    fn disk_temperature_from_nvme_and_drivetemp_hwmon() {
        let f = Fake::new();
        f.put("sys/block/nvme0n1/size", "1000");
        f.put("sys/block/nvme0n1/device/hwmon1/temp1_input", "38000");
        f.put("sys/block/sda/size", "1000");
        f.put("sys/block/sda/device/hwmon/hwmon4/temp1_input", "31000");
        let d = disk_health(&f.0);
        let t = |n: &str| {
            d.iter()
                .find(|x| x.device.as_deref() == Some(n))
                .unwrap()
                .temperature_c
        };
        assert_eq!(t("nvme0n1"), Some(38));
        assert_eq!(t("sda"), Some(31));
    }

    #[test]
    fn temperatures_prefer_hwmon_cpu() {
        let f = Fake::new();
        f.put("sys/class/hwmon/hwmon2/name", "k10temp");
        f.put("sys/class/hwmon/hwmon2/temp1_input", "61250");
        f.put("sys/class/hwmon/hwmon2/temp1_label", "Tctl");
        f.put("sys/class/hwmon/hwmon3/name", "nvme");
        f.put("sys/class/hwmon/hwmon3/temp1_input", "40000");
        let scan = scan_temperatures(&f.0, None);
        let t = klyn_core::temperature::summarize(scan);
        let cpu = t.cpu.expect("cpu");
        assert!((cpu.celsius - 61.25).abs() < 1e-9);
        assert_eq!(cpu.source, SensorSource::Hwmon);
        assert!(t.gpu.is_none());
    }

    #[test]
    fn gpu_amd_reads_sysfs_and_unknown_is_unavailable() {
        let f = Fake::new();
        f.put("sys/class/drm/card0/device/gpu_busy_percent", "37");
        f.put("sys/class/drm/card0/device/mem_info_vram_used", "1048576");
        let g = gpu_usage(&f.0, None);
        assert_eq!(g.utilization_percent, Access::Available(37.0));
        let g = gpu_usage(&Fake::new().0, None);
        assert!(matches!(g.utilization_percent, Access::Unavailable { .. }));
    }

    #[test]
    fn nvidia_output_parses() {
        assert_eq!(
            parse_nvidia_usage("42, 1024\n"),
            Some((42.0, 1024 * 1024 * 1024))
        );
        assert_eq!(parse_nvidia_usage("N/A, x"), None);
        let s = parse_nvidia_temps("55, NVIDIA GeForce RTX 3060\n");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].celsius, 55.0);
    }

    #[test]
    fn cpuinfo_groups_sockets() {
        let ci = "processor : 0\nmodel name : AMD Ryzen 5\nphysical id : 0\ncore id : 0\ncpu cores : 2\n\nprocessor : 1\nmodel name : AMD Ryzen 5\nphysical id : 0\ncore id : 1\ncpu cores : 2\n\nprocessor : 2\nmodel name : AMD Ryzen 5\nphysical id : 0\ncore id : 0\ncpu cores : 2\n\n";
        let c = parse_cpuinfo(ci, Some(4200));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].logical_processors, Some(3));
        assert_eq!(c[0].physical_cores, Some(2));
        assert_eq!(c[0].name, "AMD Ryzen 5");
    }

    #[test]
    fn hardware_reads_os_dmi_and_disks() {
        let f = Fake::new();
        f.put(
            "etc/os-release",
            "PRETTY_NAME=\"Debian GNU/Linux 12\"\nVERSION_ID=\"12\"\n",
        );
        f.put("sys/devices/virtual/dmi/id/board_vendor", "ASUS");
        f.put("sys/block/sda/size", "2048");
        f.put("sys/block/sda/device/model", "Samsung SSD");
        f.put("sys/block/sda/queue/rotational", "0");
        f.put("sys/block/loop0/size", "10");
        let h = hardware(&f.0, &[]);
        assert_eq!(h.os_caption.as_deref(), Some("Debian GNU/Linux 12"));
        assert_eq!(h.board_manufacturer.as_deref(), Some("ASUS"));
        assert_eq!(h.disks.len(), 1);
        assert_eq!(h.disks[0].size_bytes, Some(1_048_576));
        assert_eq!(h.disks[0].media_type.as_deref(), Some("SSD"));
    }

    #[test]
    fn this_machine_never_panics() {
        let _ = LinuxMemoryDetail.memory_detail();
        let _ = LinuxBattery.battery();
        let _ = LinuxTemperature.scan();
        let _ = LinuxGpu.gpu_usage();
        let _ = LinuxHardware::default().hardware();
        let _ = LinuxDiskHealth.disk_health();
    }
}

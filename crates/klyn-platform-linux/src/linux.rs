use crate::cmd;
use crate::parse::{self, CpuTimes};
use klyn_core::{Metric, MetricKind, SampleWindow, Unit};
use klyn_platform::model::{Access, MemoryInfo, ProcessInfo, UptimeInfo, VolumeInfo};
use klyn_platform::{PlatformError, ProcessSource, SystemMetrics};
use std::fs;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CPU_SOURCE: &str = "/proc/stat";
/// Jiffies por segundo no Linux (USER_HZ é 100 em todas as arquiteturas suportadas).
const USER_HZ: u64 = 100;

fn read(path: &str) -> Result<String, PlatformError> {
    fs::read_to_string(path).map_err(|e| PlatformError::Os(format!("{path}: {e}")))
}

/// Intervalo mínimo entre duas leituras de volumes: o `df` é um processo externo.
const VOLUMES_EVERY: Duration = Duration::from_secs(5);
/// Depois de uma falha (por exemplo `df` preso numa montagem parada), espera mais antes de tentar.
const VOLUMES_RETRY: Duration = Duration::from_secs(60);
/// Prazo do `df`; passado isso o processo é encerrado e vale o último resultado.
const VOLUMES_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Default)]
struct VolumeCache {
    at: Option<Instant>,
    failed: bool,
    value: Vec<VolumeInfo>,
}

pub struct LinuxMetrics {
    last: Mutex<Option<(Instant, CpuTimes)>>,
    volumes: Mutex<VolumeCache>,
}

impl LinuxMetrics {
    pub fn new() -> Result<Self, PlatformError> {
        let first = parse::cpu_times(&read("/proc/stat")?);
        Ok(Self {
            last: Mutex::new(first.map(|t| (Instant::now(), t))),
            volumes: Mutex::new(VolumeCache::default()),
        })
    }
}

impl SystemMetrics for LinuxMetrics {
    fn cpu_usage(&self) -> Result<Metric, PlatformError> {
        let now_t = parse::cpu_times(&read("/proc/stat")?)
            .ok_or_else(|| PlatformError::Os("formato inesperado em /proc/stat".into()))?;
        let now = Instant::now();
        let mut last = self
            .last
            .lock()
            .map_err(|_| PlatformError::Os("estado interno corrompido".into()))?;
        let prev = last.replace((now, now_t));
        let elapsed = prev
            .map(|(t, _)| now.duration_since(t).as_millis())
            .unwrap_or(0)
            .clamp(1, u128::from(u32::MAX)) as u32;
        let window =
            SampleWindow::from_millis(elapsed).map_err(|e| PlatformError::Os(e.to_string()))?;
        let pct = prev.and_then(|(_, p)| parse::cpu_percent(p, now_t));
        Ok(match pct {
            Some(v) => Metric::percent(MetricKind::CpuUsage, v, window, CPU_SOURCE)
                .map_err(|e| PlatformError::Os(e.to_string()))?,
            None => Metric::unavailable(
                MetricKind::CpuUsage,
                Unit::Percent,
                window,
                CPU_SOURCE,
                "aguardando a segunda amostra",
            ),
        })
    }

    fn memory(&self) -> Result<MemoryInfo, PlatformError> {
        let (total, used) = parse::memory(&read("/proc/meminfo")?)
            .ok_or_else(|| PlatformError::Os("formato inesperado em /proc/meminfo".into()))?;
        Ok(MemoryInfo {
            total_bytes: total,
            used_bytes: used,
            source: "/proc/meminfo (MemTotal - MemAvailable)".into(),
        })
    }

    fn uptime(&self) -> Result<UptimeInfo, PlatformError> {
        let seconds = parse::uptime_seconds(&read("/proc/uptime")?)
            .ok_or_else(|| PlatformError::Os("formato inesperado em /proc/uptime".into()))?;
        Ok(UptimeInfo { seconds })
    }

    fn volumes(&self) -> Result<Vec<VolumeInfo>, PlatformError> {
        let mut cache = self
            .volumes
            .lock()
            .map_err(|_| PlatformError::Os("estado interno corrompido".into()))?;
        let wait = if cache.failed {
            VOLUMES_RETRY
        } else {
            VOLUMES_EVERY
        };
        if cache.at.is_some_and(|t| t.elapsed() < wait) {
            return if cache.failed && cache.value.is_empty() {
                Err(PlatformError::Os("df não respondeu".into()))
            } else {
                Ok(cache.value.clone())
            };
        }
        cache.at = Some(Instant::now());
        // `df` do próprio sistema, só discos locais (`-l`: não toca em NFS/SMB parados), com prazo,
        // sem shell e em idioma neutro.
        match cmd::run("df", &["-P", "-B1", "-T", "-l"], VOLUMES_TIMEOUT) {
            Some(text) => {
                cache.failed = false;
                cache.value = parse::volumes(&text)
                    .into_iter()
                    .map(|v| VolumeInfo {
                        is_system: v.mount == "/",
                        mount: v.mount,
                        label: None,
                        file_system: Some(v.file_system),
                        total_bytes: v.total_bytes,
                        free_bytes: v.free_bytes,
                    })
                    .collect();
                Ok(cache.value.clone())
            }
            None => {
                cache.failed = true;
                if cache.value.is_empty() {
                    Err(PlatformError::Os("df não respondeu a tempo".into()))
                } else {
                    Ok(cache.value.clone())
                }
            }
        }
    }
}

#[derive(Debug, Default)]
pub struct LinuxProcesses;

fn page_size() -> u64 {
    4096
}

impl ProcessSource for LinuxProcesses {
    fn processes(&self) -> Result<Vec<ProcessInfo>, PlatformError> {
        let dir = fs::read_dir("/proc").map_err(|e| PlatformError::Os(format!("/proc: {e}")))?;
        let mut out = Vec::new();
        for entry in dir.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            // O processo pode ter terminado entre a listagem e a leitura: simplesmente some.
            let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
                continue;
            };
            let Some(p) = parse::proc_stat(&stat) else {
                continue;
            };
            let path = match fs::read_link(format!("/proc/{pid}/exe")) {
                Ok(p) => Access::Available(p.to_string_lossy().into_owned()),
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Access::Denied,
                Err(_) => Access::Unavailable {
                    reason: "processo do sistema sem executável".into(),
                },
            };
            // VmRSS e RssAnon (kB) vêm de /proc/<pid>/status, sem depender do tamanho da página.
            let status = fs::read_to_string(format!("/proc/{pid}/status")).ok();
            let kb = |key: &str| {
                status
                    .as_deref()
                    .and_then(|s| crate::sysfs::meminfo_bytes(s, key))
            };
            let working_set =
                kb("VmRSS").unwrap_or_else(|| p.rss_pages.saturating_mul(page_size()));
            out.push(ProcessInfo {
                pid,
                parent_pid: Access::Available(p.parent_pid),
                image_name: p.name,
                path,
                working_set_bytes: Access::Available(working_set),
                // Memória anônima do processo (heap e pilhas), a parte que só ele usa.
                private_bytes: kb("RssAnon").map_or(
                    Access::Unavailable {
                        reason: "o kernel não informa RssAnon em /proc/<pid>/status".into(),
                    },
                    Access::Available,
                ),
                threads: Access::Available(p.threads),
                // 1 jiffy = 1/USER_HZ s; a unidade do modelo é 100 ns.
                cpu_time_100ns: Access::Available(
                    p.cpu_jiffies.saturating_mul(10_000_000 / USER_HZ),
                ),
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_this_machine() {
        let m = LinuxMetrics::new().expect("metrics");
        assert!(m.memory().expect("mem").total_bytes > 0);
        assert!(m.uptime().is_ok());
        assert!(m.volumes().is_ok());
        assert!(m.cpu_usage().is_ok());
        let procs = LinuxProcesses.processes().expect("procs");
        let me = std::process::id();
        assert!(procs.iter().any(|p| p.pid == me));
    }
}

//! Vazão de disco (`/proc/diskstats`) e de rede (`/proc/net/dev`) entre duas leituras.
//! A primeira leitura só guarda o ponto de partida; a taxa existe a partir da segunda.

use std::sync::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IoReading {
    pub disk_read_bps: Option<f64>,
    pub disk_write_bps: Option<f64>,
    pub net_down_bps: Option<f64>,
    pub net_up_bps: Option<f64>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counters {
    pub disk_read: u64,
    pub disk_write: u64,
    pub net_down: u64,
    pub net_up: u64,
}

/// Dispositivos inteiros (não partições, loop, ram, dm): setores lidos e escritos, em bytes.
pub fn disk_totals(diskstats: &str, whole_disk: impl Fn(&str) -> bool) -> (u64, u64) {
    let (mut r, mut w) = (0u64, 0u64);
    for l in diskstats.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 10 || !whole_disk(f[2]) {
            continue;
        }
        r = r.saturating_add(f[5].parse::<u64>().unwrap_or(0).saturating_mul(512));
        w = w.saturating_add(f[9].parse::<u64>().unwrap_or(0).saturating_mul(512));
    }
    (r, w)
}

/// Bytes recebidos e enviados nas interfaces aceitas por `physical` (e nunca em `lo`).
pub fn net_totals(netdev: &str, physical: impl Fn(&str) -> bool) -> (u64, u64) {
    let (mut d, mut u) = (0u64, 0u64);
    for l in netdev.lines() {
        let Some((name, rest)) = l.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name == "lo" || !physical(name) {
            continue;
        }
        let f: Vec<&str> = rest.split_whitespace().collect();
        if f.len() < 9 {
            continue;
        }
        d = d.saturating_add(f[0].parse::<u64>().unwrap_or(0));
        u = u.saturating_add(f[8].parse::<u64>().unwrap_or(0));
    }
    (d, u)
}

/// Taxa em bytes por segundo entre dois contadores; `None` se o contador recuou.
pub fn rate(prev: u64, now: u64, secs: f64) -> Option<f64> {
    (secs > 0.0 && now >= prev).then(|| (now - prev) as f64 / secs)
}

/// Interface com dispositivo de verdade (placa, Wi-Fi, USB). Túneis de VPN, pontes, `veth` e
/// `docker0` não têm `device` em `/sys/class/net`: o tráfego deles já passou por uma placa e
/// contá-los de novo dobraria a taxa.
fn is_physical_interface(name: &str) -> bool {
    std::path::Path::new("/sys/class/net")
        .join(name)
        .join("device")
        .exists()
}

fn is_whole_disk(name: &str) -> bool {
    if ["loop", "ram", "dm-", "md", "sr", "zram", "fd"]
        .iter()
        .any(|p| name.starts_with(p))
    {
        return false;
    }
    // Disco inteiro tem a pasta em /sys/block; partição vive dentro dela.
    std::path::Path::new("/sys/block").join(name).exists()
}

#[derive(Debug, Default)]
pub struct LinuxIoRates {
    last: Mutex<Option<(Instant, Counters)>>,
}

impl LinuxIoRates {
    pub fn new() -> Result<Self, String> {
        Ok(Self::default())
    }

    pub fn read(&self) -> Result<IoReading, String> {
        let ds = std::fs::read_to_string("/proc/diskstats").map_err(|e| e.to_string())?;
        let nd = std::fs::read_to_string("/proc/net/dev").map_err(|e| e.to_string())?;
        let (disk_read, disk_write) = disk_totals(&ds, is_whole_disk);
        let (net_down, net_up) = net_totals(&nd, is_physical_interface);
        let now = (
            Instant::now(),
            Counters {
                disk_read,
                disk_write,
                net_down,
                net_up,
            },
        );
        let mut g = self.last.lock().unwrap_or_else(|p| p.into_inner());
        let prev = g.replace(now);
        let Some((t0, c0)) = prev else {
            return Ok(IoReading::default());
        };
        let secs = now.0.duration_since(t0).as_secs_f64();
        let c = now.1;
        Ok(IoReading {
            disk_read_bps: rate(c0.disk_read, c.disk_read, secs),
            disk_write_bps: rate(c0.disk_write, c.disk_write, secs),
            net_down_bps: rate(c0.net_down, c.net_down, secs),
            net_up_bps: rate(c0.net_up, c.net_up, secs),
            notes: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_whole_disks_only() {
        let ds = "   8 0 sda 1 0 100 0 1 0 50 0 0 0 0\n   8 1 sda1 1 0 90 0 1 0 40 0 0 0 0\n";
        // campos: major minor nome reads merged sectors_read ms writes merged sectors_written
        let (r, w) = disk_totals(ds, |n| n == "sda");
        assert_eq!((r, w), (100 * 512, 50 * 512));
    }

    #[test]
    fn net_counts_only_accepted_interfaces() {
        let nd = "h\nh\n  eth0: 1000 1 0 0 0 0 0 0 200 1 0 0 0 0 0 0\n  wg0: 900 1 0 0 0 0 0 0 150 1 0 0 0 0 0 0\n";
        assert_eq!(net_totals(nd, |n| n == "eth0"), (1000, 200));
    }

    #[test]
    fn net_skips_loopback() {
        let nd = "Inter-|   Receive\n face |bytes packets errs drop fifo frame compressed multicast|bytes packets\n    lo: 500 1 0 0 0 0 0 0 500 1 0 0 0 0 0 0\n  eth0: 1000 1 0 0 0 0 0 0 200 1 0 0 0 0 0 0\n";
        assert_eq!(net_totals(nd, |n| n != "docker0"), (1000, 200));
    }

    #[test]
    fn rate_rejects_going_backwards() {
        assert_eq!(rate(10, 30, 2.0), Some(10.0));
        assert_eq!(rate(30, 10, 2.0), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn first_read_is_measuring_then_rates() {
        let r = LinuxIoRates::new().expect("new");
        let first = r.read().expect("first");
        assert_eq!(first, IoReading::default());
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(r.read().is_ok());
    }
}

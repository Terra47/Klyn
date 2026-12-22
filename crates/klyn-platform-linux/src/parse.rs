//! Leitores puros dos arquivos de `/proc`. Recebem texto e devolvem números; nada aqui
//! toca o sistema, então são testados em qualquer plataforma. Entrada estranha vira `None`.

/// Tempos acumulados de CPU em "jiffies" (linha `cpu` de `/proc/stat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub busy: u64,
    pub total: u64,
}

/// Lê a primeira linha `cpu ...` de `/proc/stat`. Ocioso = idle + iowait.
pub fn cpu_times(stat: &str) -> Option<CpuTimes> {
    let line = stat.lines().find(|l| l.starts_with("cpu "))?;
    let v: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .map(|x| x.parse::<u64>().ok())
        .collect::<Option<_>>()?;
    if v.len() < 4 {
        return None;
    }
    let idle = v[3].checked_add(v.get(4).copied().unwrap_or(0))?;
    // guest e guest_nice (colunas 9 e 10) já estão dentro de user e nice: não entram na soma.
    let total = v.iter().take(8).try_fold(0u64, |a, b| a.checked_add(*b))?;
    Some(CpuTimes {
        busy: total.checked_sub(idle)?,
        total,
    })
}

/// Uso entre duas amostras, de 0 a 100. `None` se não houve avanço do relógio.
pub fn cpu_percent(prev: CpuTimes, now: CpuTimes) -> Option<f64> {
    let total = now.total.checked_sub(prev.total)?;
    let busy = now.busy.checked_sub(prev.busy)?;
    if total == 0 {
        return None;
    }
    Some((busy as f64 / total as f64 * 100.0).clamp(0.0, 100.0))
}

/// (total, em uso) em bytes. Em uso = total - MemAvailable, como `free` e o kernel calculam.
pub fn memory(meminfo: &str) -> Option<(u64, u64)> {
    let kb = |key: &str| -> Option<u64> {
        let line = meminfo.lines().find(|l| l.starts_with(key))?;
        line.split_whitespace().nth(1)?.parse::<u64>().ok()
    };
    let total = kb("MemTotal:")?.checked_mul(1024)?;
    let avail = kb("MemAvailable:")?.checked_mul(1024)?;
    if total == 0 || avail > total {
        return None;
    }
    Some((total, total - avail))
}

/// Segundos ligado, do primeiro campo de `/proc/uptime`.
pub fn uptime_seconds(uptime: &str) -> Option<u64> {
    let s: f64 = uptime.split_whitespace().next()?.parse().ok()?;
    if s.is_finite() && s >= 0.0 {
        Some(s as u64)
    } else {
        None
    }
}

/// Campos que usamos de `/proc/<pid>/stat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcStat {
    pub name: String,
    pub parent_pid: u32,
    pub threads: u32,
    /// utime + stime em jiffies.
    pub cpu_jiffies: u64,
    pub rss_pages: u64,
}

/// O nome fica entre parênteses e pode conter espaços e parênteses; o resto vem depois do último `)`.
pub fn proc_stat(stat: &str) -> Option<ProcStat> {
    let open = stat.find('(')?;
    let close = stat.rfind(')')?;
    if close < open {
        return None;
    }
    let name = stat[open + 1..close].to_string();
    let rest: Vec<&str> = stat[close + 1..].split_whitespace().collect();
    // rest[0] = state (campo 3); ppid = campo 4 -> rest[1]; utime = 14 -> rest[11];
    // stime = 15 -> rest[12]; num_threads = 20 -> rest[17]; rss = 24 -> rest[21].
    let get = |i: usize| rest.get(i)?.parse::<u64>().ok();
    Some(ProcStat {
        name,
        parent_pid: u32::try_from(get(1)?).ok()?,
        threads: u32::try_from(get(17)?).ok()?,
        cpu_jiffies: get(11)?.checked_add(get(12)?)?,
        rss_pages: get(21)?,
    })
}

/// Um volume lido da saída de `df -P -B1 -T`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volume {
    pub device: String,
    pub mount: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

/// Sistemas de arquivos que representam armazenamento de verdade. Os virtuais (tmpfs, proc,
/// overlay, squashfs de snaps...) ficam de fora para não poluir a lista.
const REAL_FILE_SYSTEMS: &[&str] = &[
    "ext2", "ext3", "ext4", "xfs", "btrfs", "f2fs", "zfs", "vfat", "exfat", "ntfs", "ntfs3",
    "fuseblk", "jfs", "reiserfs", "hfsplus",
];

/// Lê a saída de `df -P -B1 -T`: `Filesystem Type 1-blocks Used Available Capacity Mounted on`.
/// Pontos de montagem podem ter espaços, então tudo depois da 6ª coluna é o ponto de montagem.
pub fn volumes(df: &str) -> Vec<Volume> {
    let mut out = Vec::new();
    for line in df.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 7 {
            continue;
        }
        let fs = cols[1];
        if !REAL_FILE_SYSTEMS.contains(&fs) {
            continue;
        }
        let (Ok(total), Ok(avail)) = (cols[2].parse::<u64>(), cols[4].parse::<u64>()) else {
            continue;
        };
        if total == 0 || avail > total {
            continue;
        }
        let mount = line
            .split_whitespace()
            .skip(6)
            .collect::<Vec<_>>()
            .join(" ");
        // Subvolumes btrfs e montagens "bind" repetem o mesmo dispositivo: vale uma só entrada,
        // de preferência a da raiz.
        let device = cols[0].to_string();
        if let Some(prev) = out.iter_mut().find(|v: &&mut Volume| {
            v.mount == mount || (device.starts_with("/dev/") && v.device == device)
        }) {
            if mount == "/" {
                prev.mount = mount;
            }
            continue;
        }
        out.push(Volume {
            device,
            mount,
            file_system: fs.to_string(),
            total_bytes: total,
            free_bytes: avail,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_times_and_percent() {
        let a = cpu_times("cpu  100 0 100 700 100 0 0 0 0 0\ncpu0 1 1 1 1 1 1 1 1 1 1\n");
        let b = cpu_times("cpu  200 0 200 750 100 0 0 0 0 0\n");
        let (a, b) = (a.expect("a"), b.expect("b"));
        assert_eq!(a.total, 1000);
        assert_eq!(a.busy, 200);
        // delta total 250, delta busy 200 -> 80%
        let p = cpu_percent(a, b).expect("p");
        assert!((p - 80.0).abs() < 0.01);
    }

    #[test]
    fn cpu_rejects_garbage_and_no_progress() {
        assert!(cpu_times("").is_none());
        assert!(cpu_times("cpu  1 2\n").is_none());
        assert!(cpu_times("cpu  a b c d\n").is_none());
        let t = CpuTimes { busy: 5, total: 10 };
        assert!(cpu_percent(t, t).is_none());
        // contador que voltou para trás
        assert!(cpu_percent(CpuTimes { busy: 9, total: 20 }, t).is_none());
    }

    #[test]
    fn memory_uses_available() {
        let m = "MemTotal:       16000000 kB\nMemFree: 1 kB\nMemAvailable:    4000000 kB\n";
        assert_eq!(memory(m), Some((16_000_000 * 1024, 12_000_000 * 1024)));
        assert!(memory("MemTotal: 1 kB\n").is_none());
        assert!(memory("MemTotal: 1 kB\nMemAvailable: 2 kB\n").is_none());
    }

    #[test]
    fn uptime() {
        assert_eq!(uptime_seconds("12345.67 999.0\n"), Some(12345));
        assert_eq!(uptime_seconds("x"), None);
        assert_eq!(uptime_seconds("-1 0"), None);
    }

    #[test]
    fn proc_stat_handles_tricky_names() {
        let s = "42 (my (weird) app) S 1 42 42 0 -1 4194560 100 0 0 0 7 3 0 0 20 0 5 0 100 1000 250 18446744073709551615";
        let p = proc_stat(s).expect("stat");
        assert_eq!(p.name, "my (weird) app");
        assert_eq!(p.parent_pid, 1);
        assert_eq!(p.cpu_jiffies, 10);
        assert_eq!(p.threads, 5);
        assert_eq!(p.rss_pages, 250);
        assert!(proc_stat("garbage").is_none());
        assert!(proc_stat("1 (x) S 1").is_none());
    }

    /// Entradas aleatórias (determinísticas) nunca podem causar pânico.
    #[test]
    fn random_input_never_panics() {
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let alphabet: Vec<char> = "() 0123456789abcS\n-.:\u{e9}".chars().collect();
        for _ in 0..3000 {
            let mut s = String::new();
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let len = (seed >> 40) as usize % 200;
            for _ in 0..len {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                s.push(alphabet[(seed >> 33) as usize % alphabet.len()]);
            }
            let _ = cpu_times(&s);
            let _ = memory(&s);
            let _ = uptime_seconds(&s);
            let _ = proc_stat(&s);
            let _ = proc_stat(&format!(
                "1 ({s}) S 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1"
            ));
        }
    }

    #[test]
    fn volumes_keep_only_real_file_systems() {
        let df = "Filesystem Type 1-blocks Used Available Capacity Mounted on\n\
/dev/sda2 ext4 100000 40000 60000 40% /\n\
tmpfs tmpfs 5000 0 5000 0% /run\n\
/dev/sdb1 vfat 2000 500 1500 25% /media/my usb\n\
/dev/loop0 squashfs 100 100 0 100% /snap/core\n\
/dev/sda2 ext4 100000 40000 60000 40% /\n\
bad ext4 x y z 1% /bad\n";
        let v = volumes(df);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].mount, "/");
        assert_eq!(v[0].free_bytes, 60000);
        assert_eq!(v[1].mount, "/media/my usb");
        assert!(volumes("").is_empty());
    }

    #[test]
    fn btrfs_subvolumes_and_binds_count_once() {
        let df = "Filesystem Type 1-blocks Used Available Capacity Mounted on\n\
/dev/nvme0n1p2 btrfs 1000 400 600 40% /home\n\
/dev/nvme0n1p2 btrfs 1000 400 600 40% /\n\
/dev/nvme0n1p2 btrfs 1000 400 600 40% /var/cache\n\
/dev/nvme0n1p1 vfat 100 10 90 10% /boot/efi\n";
        let v = volumes(df);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].mount, "/");
        assert_eq!(v[1].mount, "/boot/efi");
    }

    #[test]
    fn guest_time_is_not_counted_twice() {
        let t = cpu_times("cpu  100 0 100 700 100 0 0 0 50 0\n").expect("t");
        assert_eq!(t.total, 1000);
    }
}

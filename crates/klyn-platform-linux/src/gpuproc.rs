//! GPU e memória de vídeo por processo, lidas do `fdinfo` do DRM (`/proc/<pid>/fdinfo/<fd>`),
//! que o kernel publica para cada descritor aberto em `/dev/dri`. É a mesma fonte do `nvtop` e do
//! `gputop`: leitura em modo usuário, sem driver do Klyn e sem tocar nos processos. O que o kernel
//! não informa fica vazio. Drivers que não publicam o fdinfo (NVIDIA proprietário) não aparecem.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

/// Um cliente DRM (um contexto aberto) lido de um arquivo `fdinfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrmClient {
    pub driver: String,
    pub client_id: String,
    pub pdev: String,
    /// Tempo de uso acumulado por motor, em nanossegundos.
    pub engines_ns: BTreeMap<String, u64>,
    /// Memória de vídeo dedicada em uso, em bytes, se o driver informar.
    pub vram_bytes: Option<u64>,
}

fn kib_to_bytes(v: &str) -> Option<u64> {
    let mut it = v.split_whitespace();
    let n: u64 = it.next()?.parse().ok()?;
    let mult = match it.next() {
        None | Some("B") => 1,
        Some("KiB") => 1024,
        Some("MiB") => 1024 * 1024,
        Some("GiB") => 1024 * 1024 * 1024,
        _ => return None,
    };
    n.checked_mul(mult)
}

/// Lê um `fdinfo`; `None` quando o arquivo não é de um cliente DRM.
pub fn parse_fdinfo(text: &str) -> Option<DrmClient> {
    let mut driver = None;
    let mut client_id = String::new();
    let mut pdev = String::new();
    let mut engines_ns = BTreeMap::new();
    let mut amd_vram = None;
    let mut resident_vram: u64 = 0;
    let mut has_resident = false;
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "drm-driver" => driver = Some(value.to_owned()),
            "drm-client-id" => client_id = value.to_owned(),
            "drm-pdev" => pdev = value.to_owned(),
            "drm-memory-vram" => amd_vram = kib_to_bytes(value),
            _ => {
                if let Some(engine) = key.strip_prefix("drm-engine-") {
                    if engine.starts_with("capacity-") {
                        continue;
                    }
                    if let Some(ns) = value
                        .strip_suffix("ns")
                        .and_then(|n| n.trim().parse::<u64>().ok())
                    {
                        engines_ns.insert(engine.to_owned(), ns);
                    }
                } else if let Some(region) = key.strip_prefix("drm-resident-") {
                    // i915 e xe: regiões de memória dedicada se chamam `local*` ou `vram*`.
                    if region.starts_with("local") || region.starts_with("vram") {
                        if let Some(b) = kib_to_bytes(value) {
                            resident_vram = resident_vram.saturating_add(b);
                            has_resident = true;
                        }
                    }
                }
            }
        }
    }
    Some(DrmClient {
        driver: driver?,
        client_id,
        pdev,
        engines_ns,
        vram_bytes: amd_vram.or(has_resident.then_some(resident_vram)),
    })
}

/// Leitura de um processo: uso acumulado por motor (somado entre seus clientes) e memória.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProcSample {
    pub name: String,
    pub engines_ns: BTreeMap<String, u64>,
    pub vram_bytes: Option<u64>,
    pub has_engines: bool,
}

/// Junta os clientes de um mesmo processo, contando uma vez cada (driver, dispositivo, cliente):
/// o mesmo contexto pode estar aberto em vários descritores.
pub fn merge_clients(clients: &[DrmClient]) -> ProcSample {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = ProcSample::default();
    for c in clients {
        if !seen.insert((c.driver.clone(), c.pdev.clone(), c.client_id.clone())) {
            continue;
        }
        for (k, v) in &c.engines_ns {
            *out.engines_ns.entry(k.clone()).or_insert(0) += v;
            out.has_engines = true;
        }
        if let Some(v) = c.vram_bytes {
            *out.vram_bytes.get_or_insert(0) += v;
        }
    }
    out
}

/// Porcentagem de uso: o motor mais ocupado do processo, como o Gerenciador de Tarefas faz.
/// `None` se não há dois pontos de medida, se o contador recuou ou se o processo é novo.
pub fn utilization(prev: &ProcSample, now: &ProcSample, elapsed_ns: f64) -> Option<f64> {
    if elapsed_ns <= 0.0 || !now.has_engines || !prev.has_engines {
        return None;
    }
    let mut best: Option<f64> = None;
    for (engine, &n) in &now.engines_ns {
        let Some(&p) = prev.engines_ns.get(engine) else {
            continue;
        };
        if n < p {
            return None;
        }
        let pct = ((n - p) as f64 / elapsed_ns * 100.0).clamp(0.0, 100.0);
        best = Some(best.map_or(pct, |b| b.max(pct)));
    }
    best
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuProcess {
    pub pid: u32,
    pub name: String,
    pub utilization_percent: Option<f64>,
    pub vram_bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GpuProcessReading {
    pub processes: Vec<GpuProcess>,
    /// Primeira leitura: a porcentagem só existe a partir da segunda.
    pub measuring: bool,
    /// Processos de outros usuários cujo fdinfo o sistema não deixou ler.
    pub denied: u32,
}

/// Percorre `proc_root` (normalmente `/proc`) e devolve a amostra de cada processo com GPU aberta.
pub fn scan(proc_root: &Path) -> (HashMap<u32, ProcSample>, u32) {
    let mut out = HashMap::new();
    let mut denied = 0;
    let Ok(entries) = fs::read_dir(proc_root) else {
        return (out, denied);
    };
    for e in entries.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let fd_dir = e.path().join("fd");
        let fds = match fs::read_dir(&fd_dir) {
            Ok(d) => d,
            Err(err) => {
                if err.kind() == std::io::ErrorKind::PermissionDenied {
                    denied += 1;
                }
                continue;
            }
        };
        let mut clients = Vec::new();
        for fd in fds.flatten() {
            let is_drm = fs::read_link(fd.path())
                .map(|t| t.starts_with("/dev/dri"))
                .unwrap_or(false);
            if !is_drm {
                continue;
            }
            let info = e.path().join("fdinfo").join(fd.file_name());
            if let Some(c) = fs::read_to_string(info)
                .ok()
                .as_deref()
                .and_then(parse_fdinfo)
            {
                clients.push(c);
            }
        }
        if clients.is_empty() {
            continue;
        }
        let mut sample = merge_clients(&clients);
        sample.name = fs::read_to_string(e.path().join("comm"))
            .map(|s| s.trim().to_owned())
            .unwrap_or_default();
        out.insert(pid, sample);
    }
    (out, denied)
}

/// Leitor com memória da amostra anterior, para calcular a porcentagem entre duas chamadas.
#[derive(Debug, Default)]
pub struct LinuxGpuProcesses {
    last: Mutex<Option<(Instant, HashMap<u32, ProcSample>)>>,
}

impl LinuxGpuProcesses {
    pub fn new() -> Result<Self, String> {
        Ok(Self::default())
    }

    pub fn read(&self) -> Result<GpuProcessReading, String> {
        self.read_from(Path::new("/proc"))
    }

    pub fn read_from(&self, proc_root: &Path) -> Result<GpuProcessReading, String> {
        let (now, denied) = scan(proc_root);
        let at = Instant::now();
        let prev = self
            .last
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .replace((at, now.clone()));
        let measuring = prev.is_none();
        let mut processes: Vec<GpuProcess> = now
            .iter()
            .map(|(&pid, cur)| {
                let pct = prev.as_ref().and_then(|(t0, before)| {
                    let elapsed = at.duration_since(*t0).as_nanos() as f64;
                    utilization(before.get(&pid)?, cur, elapsed)
                });
                GpuProcess {
                    pid,
                    name: cur.name.clone(),
                    utilization_percent: pct,
                    vram_bytes: cur.vram_bytes,
                }
            })
            .collect();
        processes.sort_by(|a, b| {
            b.utilization_percent
                .unwrap_or(-1.0)
                .total_cmp(&a.utilization_percent.unwrap_or(-1.0))
                .then(b.vram_bytes.cmp(&a.vram_bytes))
                .then(a.pid.cmp(&b.pid))
        });
        Ok(GpuProcessReading {
            processes,
            measuring,
            denied,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AMD: &str = "pos:\t0\nflags:\t02100002\ndrm-driver:\tamdgpu\ndrm-client-id:\t8\ndrm-pdev:\t0000:03:00.0\npasid:\t32771\ndrm-memory-vram:\t1020 KiB\ndrm-memory-gtt: \t140 KiB\ndrm-engine-gfx:\t1000 ns\ndrm-engine-compute:\t0 ns\n";
    const I915: &str = "drm-driver:\ti915\ndrm-client-id:\t4\ndrm-pdev:\t0000:00:02.0\ndrm-total-local0:\t8 MiB\ndrm-resident-local0:\t4 MiB\ndrm-engine-render:\t500 ns\ndrm-engine-capacity-render:\t1\n";

    #[test]
    fn parses_amdgpu() {
        let c = parse_fdinfo(AMD).expect("cliente");
        assert_eq!(c.driver, "amdgpu");
        assert_eq!(c.vram_bytes, Some(1020 * 1024));
        assert_eq!(c.engines_ns.get("gfx"), Some(&1000));
        assert_eq!(c.engines_ns.len(), 2);
    }

    #[test]
    fn parses_i915_resident_and_ignores_capacity() {
        let c = parse_fdinfo(I915).expect("cliente");
        assert_eq!(c.vram_bytes, Some(4 * 1024 * 1024));
        assert_eq!(c.engines_ns.keys().collect::<Vec<_>>(), vec!["render"]);
    }

    #[test]
    fn non_drm_file_is_ignored() {
        assert_eq!(parse_fdinfo("pos:\t0\nflags:\t02\n"), None);
    }

    #[test]
    fn same_client_on_two_descriptors_counts_once() {
        let c = parse_fdinfo(AMD).expect("cliente");
        let m = merge_clients(&[c.clone(), c]);
        assert_eq!(m.vram_bytes, Some(1020 * 1024));
        assert_eq!(m.engines_ns.get("gfx"), Some(&1000));
    }

    #[test]
    fn utilization_is_busiest_engine_and_none_on_reset() {
        let mk = |gfx, comp| ProcSample {
            engines_ns: BTreeMap::from([("gfx".into(), gfx), ("compute".into(), comp)]),
            has_engines: true,
            ..Default::default()
        };
        let u = utilization(&mk(0, 0), &mk(500, 200), 1000.0);
        assert_eq!(u, Some(50.0));
        assert_eq!(utilization(&mk(500, 0), &mk(100, 0), 1000.0), None);
        assert_eq!(utilization(&ProcSample::default(), &mk(1, 1), 1000.0), None);
    }

    #[test]
    fn scan_reads_a_fake_proc_tree() {
        let d = tempfile::tempdir().expect("tmp");
        let p = d.path().join("42");
        fs::create_dir_all(p.join("fd")).expect("fd");
        fs::create_dir_all(p.join("fdinfo")).expect("fdinfo");
        std::os::unix::fs::symlink("/dev/dri/renderD128", p.join("fd/5")).expect("link");
        std::os::unix::fs::symlink("/dev/null", p.join("fd/6")).expect("link");
        fs::write(p.join("fdinfo/5"), AMD).expect("w");
        fs::write(p.join("fdinfo/6"), "drm-driver:\tx\n").expect("w");
        fs::write(p.join("comm"), "jogo\n").expect("w");
        let r = LinuxGpuProcesses::new().expect("new");
        let first = r.read_from(d.path()).expect("1");
        assert!(first.measuring);
        assert_eq!(first.processes.len(), 1);
        assert_eq!(first.processes[0].name, "jogo");
        assert_eq!(first.processes[0].utilization_percent, None);
        assert_eq!(first.processes[0].vram_bytes, Some(1020 * 1024));
        fs::write(p.join("fdinfo/5"), AMD.replace("1000 ns", "999999999 ns")).expect("w");
        std::thread::sleep(std::time::Duration::from_millis(20));
        let second = r.read_from(d.path()).expect("2");
        assert!(!second.measuring);
        assert!(second.processes[0].utilization_percent.is_some());
    }
}

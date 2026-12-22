//! Relatório de sessão de jogo: regras puras. Quem amostra o sistema (e decide se há um jogo em
//! primeiro plano) fica fora do núcleo; aqui só ficam o acúmulo das leituras, o resumo e a leitura
//! provável do gargalo. Leitura que o sistema não deu fica ausente (`None`), nunca vira zero.

use crate::temperature;

/// Sessões mais curtas que isto não geram relatório (abrir um menu em tela cheia não é uma sessão).
pub const MIN_SESSION_MS: i64 = 2 * 60 * 1000;
/// Leituras seguidas sem jogo ativo para dar a sessão por encerrada (evita cortar em uma falha).
pub const END_AFTER_IDLE_POLLS: u32 = 3;
/// Teto de amostras guardadas por métrica (cerca de 8 horas a cada 5 s).
const MAX_SAMPLES: usize = 6000;
/// Abaixo disto o resumo é curto demais para apontar gargalo.
const MIN_SAMPLES_FOR_BOTTLENECK: u32 = 24;

/// Uma leitura do sistema durante a sessão. Cada campo falha sozinho.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sample {
    pub cpu_percent: Option<f64>,
    pub ram_percent: Option<f64>,
    pub gpu_percent: Option<f64>,
    pub cpu_celsius: Option<f64>,
    pub gpu_celsius: Option<f64>,
    /// FPS informado pelo RTSS, se ele estiver aberto e medindo o jogo.
    pub fps: Option<f64>,
}

/// Resumo de uma métrica na sessão.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stat {
    pub avg: f64,
    pub max: f64,
    pub p95: f64,
    pub samples: u32,
}

fn stat_of(values: &[f64]) -> Option<Stat> {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let rank = ((n as f64) * 0.95).ceil() as usize;
    Some(Stat {
        avg: v.iter().sum::<f64>() / n as f64,
        max: v[n - 1],
        p95: v[rank.clamp(1, n) - 1],
        samples: u32::try_from(n).unwrap_or(u32::MAX),
    })
}

/// Relatório pronto de uma sessão.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionSummary {
    pub started_ms: i64,
    pub ended_ms: i64,
    /// Nome do programa em primeiro plano quando a sessão começou, se o sistema informou.
    pub name: Option<String>,
    pub cpu: Option<Stat>,
    pub ram: Option<Stat>,
    pub gpu: Option<Stat>,
    pub cpu_temp: Option<Stat>,
    pub gpu_temp: Option<Stat>,
    /// Quadros por segundo, só quando o RTSS informou. O Klyn não mede nem estima FPS sozinho.
    pub fps: Option<Stat>,
}

impl SessionSummary {
    pub fn duration_ms(&self) -> i64 {
        (self.ended_ms - self.started_ms).max(0)
    }

    /// Formato de texto estável para guardar no banco.
    pub fn encode(&self) -> String {
        let stat = |label: &str, s: &Option<Stat>| match s {
            Some(s) => format!("{label}={},{},{},{}\n", s.avg, s.max, s.p95, s.samples),
            None => String::new(),
        };
        format!(
            "v1\nname={}\n{}{}{}{}{}{}",
            self.name.as_deref().unwrap_or("").replace('\n', " "),
            stat("cpu", &self.cpu),
            stat("ram", &self.ram),
            stat("gpu", &self.gpu),
            stat("cpuTemp", &self.cpu_temp),
            stat("gpuTemp", &self.gpu_temp),
            stat("fps", &self.fps),
        )
    }

    pub fn decode(started_ms: i64, ended_ms: i64, text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != "v1" {
            return None;
        }
        let mut out = Self {
            started_ms,
            ended_ms,
            name: None,
            cpu: None,
            ram: None,
            gpu: None,
            cpu_temp: None,
            gpu_temp: None,
            fps: None,
        };
        for line in lines {
            let (k, v) = line.split_once('=')?;
            if k == "name" {
                out.name = (!v.is_empty()).then(|| v.to_owned());
                continue;
            }
            let mut p = v.split(',');
            let s = Stat {
                avg: p.next()?.parse().ok()?,
                max: p.next()?.parse().ok()?,
                p95: p.next()?.parse().ok()?,
                samples: p.next()?.parse().ok()?,
            };
            match k {
                "cpu" => out.cpu = Some(s),
                "ram" => out.ram = Some(s),
                "gpu" => out.gpu = Some(s),
                "cpuTemp" => out.cpu_temp = Some(s),
                "gpuTemp" => out.gpu_temp = Some(s),
                "fps" => out.fps = Some(s),
                _ => {}
            }
        }
        Some(out)
    }
}

/// O que mais provavelmente limitou a sessão. É uma leitura, não um diagnóstico.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bottleneck {
    /// Temperatura alta por tempo suficiente para o sistema reduzir o desempenho.
    Thermal,
    Gpu,
    Cpu,
    Memory,
    /// Nada passou dos limites: o PC deu conta.
    None,
    /// Dados insuficientes (sessão curta ou sem leituras) para dizer.
    Unknown,
}

impl Bottleneck {
    pub fn code(self) -> &'static str {
        match self {
            Bottleneck::Thermal => "thermal",
            Bottleneck::Gpu => "gpu",
            Bottleneck::Cpu => "cpu",
            Bottleneck::Memory => "memory",
            Bottleneck::None => "none",
            Bottleneck::Unknown => "unknown",
        }
    }
}

/// Regras simples e explicáveis, na ordem: temperatura, memória, GPU, CPU. Só usa leituras
/// medidas; sem GPU medida, a GPU nunca é apontada.
pub fn likely_bottleneck(s: &SessionSummary) -> Bottleneck {
    let enough = [s.cpu, s.ram, s.gpu]
        .iter()
        .flatten()
        .any(|x| x.samples >= MIN_SAMPLES_FOR_BOTTLENECK);
    if !enough {
        return Bottleneck::Unknown;
    }
    let hot =
        |t: &Option<Stat>| t.is_some_and(|t| temperature::level(t.p95) == temperature::Level::Hot);
    if hot(&s.cpu_temp) || hot(&s.gpu_temp) {
        return Bottleneck::Thermal;
    }
    if s.ram.is_some_and(|r| r.p95 >= 92.0) {
        return Bottleneck::Memory;
    }
    let gpu_busy = s.gpu.is_some_and(|g| g.avg >= 90.0);
    let cpu_busy = s.cpu.is_some_and(|c| c.avg >= 85.0);
    match (gpu_busy, cpu_busy) {
        (true, _) => Bottleneck::Gpu,
        (false, true) => Bottleneck::Cpu,
        _ => Bottleneck::None,
    }
}

#[derive(Debug)]
struct Running {
    started_ms: i64,
    name: Option<String>,
    cpu: Vec<f64>,
    ram: Vec<f64>,
    gpu: Vec<f64>,
    cpu_temp: Vec<f64>,
    gpu_temp: Vec<f64>,
    fps: Vec<f64>,
}

fn push_capped(v: &mut Vec<f64>, x: Option<f64>) {
    if let Some(x) = x.filter(|x| x.is_finite()) {
        if v.len() < MAX_SAMPLES {
            v.push(x);
        }
    }
}

/// Resultado de uma passada do vigia.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Sem jogo e sem sessão.
    Idle,
    /// Sessão em andamento (começou agora ou continua).
    Running,
    /// A sessão terminou. `None` quando foi curta demais para virar relatório.
    Finished(Option<Box<SessionSummary>>),
}

/// Máquina de estados da sessão. Quem chama informa, a cada passada, se há um jogo ativo.
#[derive(Debug, Default)]
pub struct SessionTracker {
    running: Option<Running>,
    idle_polls: u32,
}

impl SessionTracker {
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// `active`: nome do programa (se conhecido) quando há jogo ativo; `None` quando não há.
    /// `sample` só é chamado com a sessão em andamento, para não medir à toa.
    pub fn tick(
        &mut self,
        now_ms: i64,
        active: Option<Option<String>>,
        sample: impl FnOnce() -> Sample,
    ) -> Outcome {
        match (active, self.running.is_some()) {
            (None, false) => Outcome::Idle,
            (Some(name), false) => {
                let mut r = Running {
                    started_ms: now_ms,
                    name,
                    cpu: Vec::new(),
                    ram: Vec::new(),
                    gpu: Vec::new(),
                    cpu_temp: Vec::new(),
                    gpu_temp: Vec::new(),
                    fps: Vec::new(),
                };
                Self::add(&mut r, sample());
                self.running = Some(r);
                self.idle_polls = 0;
                Outcome::Running
            }
            (Some(name), true) => {
                self.idle_polls = 0;
                if let Some(r) = self.running.as_mut() {
                    if r.name.is_none() {
                        r.name = name;
                    }
                    Self::add(r, sample());
                }
                Outcome::Running
            }
            (None, true) => {
                self.idle_polls += 1;
                if self.idle_polls < END_AFTER_IDLE_POLLS {
                    return Outcome::Running;
                }
                self.idle_polls = 0;
                Outcome::Finished(
                    self.running
                        .take()
                        .and_then(|r| Self::finish(r, now_ms).map(Box::new)),
                )
            }
        }
    }

    fn add(r: &mut Running, s: Sample) {
        push_capped(&mut r.cpu, s.cpu_percent);
        push_capped(&mut r.ram, s.ram_percent);
        push_capped(&mut r.gpu, s.gpu_percent);
        push_capped(&mut r.cpu_temp, s.cpu_celsius);
        push_capped(&mut r.gpu_temp, s.gpu_celsius);
        push_capped(&mut r.fps, s.fps);
    }

    fn finish(r: Running, ended_ms: i64) -> Option<SessionSummary> {
        if ended_ms - r.started_ms < MIN_SESSION_MS {
            return None;
        }
        Some(SessionSummary {
            started_ms: r.started_ms,
            ended_ms,
            name: r.name,
            cpu: stat_of(&r.cpu),
            ram: stat_of(&r.ram),
            gpu: stat_of(&r.gpu),
            cpu_temp: stat_of(&r.cpu_temp),
            gpu_temp: stat_of(&r.gpu_temp),
            fps: stat_of(&r.fps),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu(v: f64) -> Sample {
        Sample {
            cpu_percent: Some(v),
            ..Sample::default()
        }
    }

    fn run(minutes: i64) -> Outcome {
        let mut t = SessionTracker::default();
        let step = 5_000;
        let mut now = 0;
        while now <= minutes * 60_000 {
            t.tick(now, Some(Some("jogo.exe".into())), || cpu(50.0));
            now += step;
        }
        let mut out = Outcome::Idle;
        for i in 0..END_AFTER_IDLE_POLLS {
            out = t.tick(now + i64::from(i) * step, None, Sample::default);
        }
        out
    }

    #[test]
    fn short_sessions_make_no_report() {
        assert_eq!(run(1), Outcome::Finished(None));
    }

    #[test]
    fn long_session_is_summarised_and_never_invents_missing_readings() {
        let Outcome::Finished(Some(s)) = run(10) else {
            panic!("esperava relatório");
        };
        assert_eq!(s.name.as_deref(), Some("jogo.exe"));
        assert_eq!(s.cpu.map(|c| c.avg), Some(50.0));
        assert!(s.gpu.is_none() && s.cpu_temp.is_none() && s.fps.is_none());
        assert_eq!(likely_bottleneck(&s), Bottleneck::None);
    }

    #[test]
    fn one_idle_poll_does_not_end_the_session() {
        let mut t = SessionTracker::default();
        t.tick(0, Some(None), Sample::default);
        assert_eq!(t.tick(5_000, None, Sample::default), Outcome::Running);
        assert!(t.is_running());
        t.tick(10_000, Some(None), Sample::default);
        assert_eq!(t.tick(15_000, None, Sample::default), Outcome::Running);
        assert_eq!(t.tick(20_000, None, Sample::default), Outcome::Running);
    }

    #[test]
    fn fps_is_summarised_only_when_the_source_gave_it() {
        let mut t = SessionTracker::default();
        let mut now = 0;
        while now <= 3 * 60_000 {
            let fps = (now % 10_000 == 0).then_some(60.0);
            t.tick(now, Some(None), || Sample {
                fps,
                ..Sample::default()
            });
            now += 5_000;
        }
        let mut out = Outcome::Idle;
        for i in 0..END_AFTER_IDLE_POLLS {
            out = t.tick(now + i64::from(i), None, Sample::default);
        }
        let Outcome::Finished(Some(s)) = out else {
            panic!("esperava relatório");
        };
        let fps = s.fps.expect("fps medido");
        assert_eq!(fps.avg, 60.0);
        assert!(fps.samples < 40);
    }

    #[test]
    fn idle_does_not_sample() {
        let mut t = SessionTracker::default();
        let o = t.tick(0, None, || panic!("não deve medir sem sessão"));
        assert_eq!(o, Outcome::Idle);
    }

    #[test]
    fn summary_round_trips_through_text() {
        let s = SessionSummary {
            started_ms: 10,
            ended_ms: 99,
            name: Some("jogo.exe".into()),
            cpu: stat_of(&[10.0, 20.0, 30.0]),
            ram: None,
            gpu: stat_of(&[95.0]),
            cpu_temp: None,
            gpu_temp: stat_of(&[70.5]),
            fps: None,
        };
        assert_eq!(SessionSummary::decode(10, 99, &s.encode()), Some(s));
        assert_eq!(SessionSummary::decode(0, 1, "lixo"), None);
    }

    fn summary(
        cpu: Option<f64>,
        gpu: Option<f64>,
        ram: Option<f64>,
        temp: Option<f64>,
    ) -> SessionSummary {
        let st = |v: Option<f64>| {
            v.map(|v| Stat {
                avg: v,
                max: v,
                p95: v,
                samples: 100,
            })
        };
        SessionSummary {
            started_ms: 0,
            ended_ms: 1,
            name: None,
            cpu: st(cpu),
            ram: st(ram),
            gpu: st(gpu),
            cpu_temp: None,
            gpu_temp: st(temp),
            fps: None,
        }
    }

    #[test]
    fn bottleneck_rules() {
        assert_eq!(
            likely_bottleneck(&summary(Some(40.0), Some(98.0), Some(50.0), None)),
            Bottleneck::Gpu
        );
        assert_eq!(
            likely_bottleneck(&summary(Some(95.0), Some(40.0), Some(50.0), None)),
            Bottleneck::Cpu
        );
        assert_eq!(
            likely_bottleneck(&summary(Some(95.0), None, Some(97.0), None)),
            Bottleneck::Memory
        );
        assert_eq!(
            likely_bottleneck(&summary(Some(95.0), Some(99.0), Some(50.0), Some(92.0))),
            Bottleneck::Thermal
        );
        assert_eq!(
            likely_bottleneck(&summary(None, None, None, None)),
            Bottleneck::Unknown
        );
    }

    #[test]
    fn unmeasured_gpu_is_never_blamed() {
        assert_eq!(
            likely_bottleneck(&summary(Some(30.0), None, Some(40.0), None)),
            Bottleneck::None
        );
    }
}

//! Leitura do FPS que o RTSS (RivaTuner Statistics Server) já mede, a partir da memória
//! compartilhada pública dele. Só leitura e só se o RTSS estiver aberto: o Klyn não injeta nada
//! no jogo, não instala nem baixa o RTSS e nunca estima FPS. Este módulo é puro: recebe os bytes
//! já copiados e devolve os valores plausíveis; qualquer dúvida vira "indisponível".
//!
//! Layout usado (RTSSSharedMemoryV2), todos os campos em `u32` little endian:
//! cabeçalho: assinatura `RTSS` (0x52545353), versão (`major << 16 | minor`), tamanho de cada
//! entrada de app, deslocamento e quantidade das entradas de app. Cada entrada de app: PID, nome
//! (260 bytes ANSI), flags, `time0`, `time1` (ms do relógio do sistema) e `frames` no intervalo.

const SIGNATURE: u32 = 0x5254_5353;
const MIN_VERSION: u32 = 2 << 16;
const NAME_LEN: usize = 260;
const OFF_NAME: usize = 4;
const OFF_TIME0: usize = OFF_NAME + NAME_LEN + 4;
const OFF_TIME1: usize = OFF_TIME0 + 4;
const OFF_FRAMES: usize = OFF_TIME1 + 4;
/// Menor entrada que contém todos os campos usados.
const MIN_ENTRY: usize = OFF_FRAMES + 4;
/// Sem quadros novos neste tempo, o app é tratado como parado.
pub const STALE_AFTER_MS: u32 = 3_000;
/// Acima disto a leitura não é plausível.
const MAX_FPS: f64 = 2_000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct AppFps {
    pub pid: u32,
    /// Caminho ou nome do executável, como o RTSS informa.
    pub name: String,
    pub fps: f64,
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at.checked_add(4)?)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Apps com FPS válido e recente. `now_tick_ms` é o relógio em ms que o RTSS usa
/// (`GetTickCount`), com volta ao zero tratada.
pub fn parse(b: &[u8], now_tick_ms: u32) -> Result<Vec<AppFps>, String> {
    if u32_at(b, 0) != Some(SIGNATURE) {
        return Err("memória compartilhada do RTSS com assinatura inesperada".into());
    }
    let version = u32_at(b, 4).unwrap_or(0);
    if version < MIN_VERSION {
        return Err("versão do RTSS antiga demais".into());
    }
    let entry = u32_at(b, 8).unwrap_or(0) as usize;
    let offset = u32_at(b, 12).unwrap_or(0) as usize;
    let count = u32_at(b, 16).unwrap_or(0) as usize;
    if entry < MIN_ENTRY || count == 0 || count > 1024 {
        return Err("tabela de aplicativos do RTSS fora do formato conhecido".into());
    }
    let mut out = Vec::new();
    for i in 0..count {
        let Some(base) = offset.checked_add(i * entry) else {
            break;
        };
        let Some(end) = base.checked_add(MIN_ENTRY) else {
            break;
        };
        if end > b.len() {
            break;
        }
        let pid = u32_at(b, base).unwrap_or(0);
        if pid == 0 {
            continue;
        }
        let (Some(t0), Some(t1), Some(frames)) = (
            u32_at(b, base + OFF_TIME0),
            u32_at(b, base + OFF_TIME1),
            u32_at(b, base + OFF_FRAMES),
        ) else {
            continue;
        };
        let span = t1.wrapping_sub(t0);
        let age = now_tick_ms.wrapping_sub(t1);
        if frames == 0 || span == 0 || span > 60_000 || age > STALE_AFTER_MS {
            continue;
        }
        let fps = f64::from(frames) * 1000.0 / f64::from(span);
        if !fps.is_finite() || fps <= 0.0 || fps > MAX_FPS {
            continue;
        }
        let raw = &b[base + OFF_NAME..base + OFF_NAME + NAME_LEN];
        let len = raw.iter().position(|c| *c == 0).unwrap_or(NAME_LEN);
        out.push(AppFps {
            pid,
            name: String::from_utf8_lossy(&raw[..len]).into_owned(),
            fps,
        });
    }
    Ok(out)
}

/// Escolhe o app do jogo: o que tem o PID da janela em primeiro plano; sem isso, só se houver
/// exatamente um app medido (senão seria chute).
pub fn pick(apps: &[AppFps], foreground_pid: Option<u32>) -> Option<&AppFps> {
    if let Some(pid) = foreground_pid {
        if let Some(a) = apps.iter().find(|a| a.pid == pid) {
            return Some(a);
        }
    }
    match apps {
        [only] => Some(only),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn buffer(entries: &[(u32, &str, u32, u32, u32)]) -> Vec<u8> {
        let entry = 300;
        let mut b = vec![0u8; 32 + entry * entries.len().max(1)];
        put(&mut b, 0, SIGNATURE);
        put(&mut b, 4, (2 << 16) | 14);
        put(&mut b, 8, entry as u32);
        put(&mut b, 12, 32);
        put(&mut b, 16, entries.len() as u32);
        for (i, (pid, name, t0, t1, frames)) in entries.iter().enumerate() {
            let base = 32 + i * entry;
            put(&mut b, base, *pid);
            b[base + OFF_NAME..base + OFF_NAME + name.len()].copy_from_slice(name.as_bytes());
            put(&mut b, base + OFF_TIME0, *t0);
            put(&mut b, base + OFF_TIME1, *t1);
            put(&mut b, base + OFF_FRAMES, *frames);
        }
        b
    }

    #[test]
    fn computes_fps_from_frames_and_interval() {
        let b = buffer(&[(10, r"C:\Jogos\jogo.exe", 1000, 2000, 60)]);
        let apps = parse(&b, 2100).expect("válido");
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, r"C:\Jogos\jogo.exe");
        assert!((apps[0].fps - 60.0).abs() < 1e-9);
    }

    #[test]
    fn stale_zero_and_absurd_entries_are_dropped() {
        let b = buffer(&[
            (1, "velho.exe", 1000, 2000, 60),
            (2, "parado.exe", 5000, 6000, 0),
            (3, "absurdo.exe", 5000, 5001, 9000),
            (0, "vazio.exe", 5000, 6000, 60),
        ]);
        assert!(parse(&b, 6100).expect("válido").is_empty());
    }

    #[test]
    fn tick_counter_wrap_is_handled() {
        let b = buffer(&[(7, "a.exe", u32::MAX - 499, 500, 30)]);
        let apps = parse(&b, 600).expect("válido");
        assert_eq!(apps.len(), 1);
        assert!((apps[0].fps - 30.0).abs() < 0.05);
    }

    #[test]
    fn unknown_layout_is_an_error_not_a_guess() {
        assert!(parse(&[0u8; 8], 0).is_err());
        let mut b = buffer(&[(1, "a.exe", 0, 1000, 60)]);
        put(&mut b, 0, 0x1234_5678);
        assert!(parse(&b, 1000).is_err());
        let mut b = buffer(&[(1, "a.exe", 0, 1000, 60)]);
        put(&mut b, 8, 16);
        assert!(parse(&b, 1000).is_err());
    }

    #[test]
    fn truncated_buffer_never_panics() {
        let b = buffer(&[(1, "a.exe", 0, 1000, 60), (2, "b.exe", 0, 1000, 60)]);
        for cut in 0..b.len() {
            let _ = parse(&b[..cut], 1000);
        }
    }

    #[test]
    fn pick_prefers_foreground_and_never_guesses_among_many() {
        let a = |pid| AppFps {
            pid,
            name: "x".into(),
            fps: 60.0,
        };
        let two = [a(1), a(2)];
        assert_eq!(pick(&two, Some(2)).map(|x| x.pid), Some(2));
        assert_eq!(pick(&two, Some(9)), None);
        assert_eq!(pick(&[a(5)], None).map(|x| x.pid), Some(5));
    }
}

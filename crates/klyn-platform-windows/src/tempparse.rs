//! Leitura do bloco de memória compartilhada do HWiNFO ("HWiNFO_SENS_SM2"), independente de SO e
//! testada em qualquer plataforma. Estruturas "pack(1)" como o HWiNFO publica; todo acesso é
//! conferido contra o tamanho do bloco, então um bloco corrompido nunca faz leitura fora dele.

use klyn_core::temperature::{RawSensor, SensorSource};

const SIGNATURE: u32 = 0x5369_5748; // "HWiS"
/// SENSOR_TYPE_TEMP no HWiNFO.
const TYPE_TEMP: u32 = 1;

fn u32_at(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off.checked_add(4)?)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn f64_at(b: &[u8], off: usize) -> Option<f64> {
    let s = b.get(off..off.checked_add(8)?)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(s);
    Some(f64::from_le_bytes(a))
}

/// Texto terminado em zero (ANSI/UTF-8 do HWiNFO), com limite de bytes.
fn text_at(b: &[u8], off: usize, max: usize) -> Option<String> {
    let s = b.get(off..off.checked_add(max)?)?;
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    Some(String::from_utf8_lossy(&s[..end]).into_owned())
}

/// Instante (segundos Unix) da última coleta do HWiNFO, gravado no cabeçalho. `None` se o bloco
/// for curto demais.
pub fn hwinfo_poll_time(b: &[u8]) -> Option<i64> {
    let s = b.get(12..20)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(s);
    Some(i64::from_le_bytes(a))
}

/// `true` quando a última coleta do HWiNFO é mais antiga que `max_age_s` (ele pausou, travou ou
/// o limite de memória compartilhada da versão gratuita acabou): os valores estão congelados.
pub fn hwinfo_is_stale(b: &[u8], now_unix_s: i64, max_age_s: i64) -> bool {
    match hwinfo_poll_time(b) {
        Some(t) if t > 0 => now_unix_s.saturating_sub(t) > max_age_s,
        _ => false,
    }
}

/// Sensores de temperatura (em °C) do bloco. `Err` se o bloco não for do HWiNFO ou estiver truncado.
pub fn parse_hwinfo(b: &[u8]) -> Result<Vec<RawSensor>, String> {
    if u32_at(b, 0) != Some(SIGNATURE) {
        return Err("bloco de memória sem a assinatura do HWiNFO".into());
    }
    let h = |off| u32_at(b, off).ok_or_else(|| "cabeçalho do HWiNFO truncado".to_string());
    let (off_sensor, size_sensor, n_sensor) = (h(20)? as usize, h(24)? as usize, h(28)? as usize);
    let (off_reading, size_reading, n_reading) =
        (h(32)? as usize, h(36)? as usize, h(40)? as usize);
    // Um elemento de leitura cabe pelo menos até o campo Value (offset 284 + 8).
    if size_reading < 292 || size_sensor < 4 + 4 + 128 {
        return Err("tamanhos de elemento do HWiNFO inesperados".into());
    }
    let mut out = Vec::new();
    for i in 0..n_reading.min(5000) {
        let base = off_reading
            .checked_add(i.checked_mul(size_reading).ok_or("overflow")?)
            .ok_or("overflow")?;
        let Some(kind) = u32_at(b, base) else { break };
        if kind != TYPE_TEMP {
            continue;
        }
        let (Some(sensor_idx), Some(value)) = (u32_at(b, base + 4), f64_at(b, base + 284)) else {
            break;
        };
        let unit = text_at(b, base + 268, 16).unwrap_or_default();
        // Só °C: nunca converte nem adivinha outra unidade. O HWiNFO grava "°C" em ANSI (0xB0),
        // que não é UTF-8; por isso o que vale é terminar em "C" e ser curto ("°C", "C").
        let unit = unit.trim();
        if !(unit.ends_with('C') && unit.chars().count() <= 3) {
            continue;
        }
        let label = text_at(b, base + 12, 128).unwrap_or_default();
        let label_user = text_at(b, base + 140, 128).unwrap_or_default();
        let label = if label.is_empty() { label_user } else { label };
        let parent = if (sensor_idx as usize) < n_sensor {
            let sb = off_sensor + sensor_idx as usize * size_sensor;
            text_at(b, sb + 8, 128).unwrap_or_default()
        } else {
            String::new()
        };
        out.push(RawSensor {
            source: SensorSource::HwInfo,
            label,
            parent,
            celsius: value,
        });
    }
    Ok(out)
}

/// Texto ANSI terminado em zero (sem exigir UTF-8).
fn ansi_at(b: &[u8], off: usize, max: usize) -> Option<String> {
    text_at(b, off, max)
}

fn f32_at(b: &[u8], off: usize) -> Option<f32> {
    u32_at(b, off).map(f32::from_bits)
}

/// MSI Afterburner, memória compartilhada "MAHMSharedMemory" (layout do SDK do RivaTuner, conforme
/// implementações públicas). Só lê entradas de temperatura em °C: fonte 0x00 (GPU) e 0x80 em
/// diante (CPU). Qualquer inconsistência vira `Err`, nunca um número.
pub fn parse_afterburner(b: &[u8]) -> Result<Vec<RawSensor>, String> {
    const SIGNATURE: u32 = 0x4D41_484D; // "MAHM"
    if u32_at(b, 0) != Some(SIGNATURE) {
        return Err("bloco de memória sem a assinatura do MSI Afterburner".into());
    }
    let h = |off| u32_at(b, off).ok_or_else(|| "cabeçalho do Afterburner truncado".to_string());
    let (header_size, n, entry_size) = (h(8)? as usize, h(12)? as usize, h(16)? as usize);
    // 5 textos de 260 bytes + data, minLimit, maxLimit, flags, gpu, srcId (6 x 4).
    const MIN_ENTRY: usize = 5 * 260 + 6 * 4;
    if entry_size < MIN_ENTRY || header_size < 20 {
        return Err("tamanhos do Afterburner inesperados".into());
    }
    let mut out = Vec::new();
    for i in 0..n.min(512) {
        let base = header_size
            .checked_add(i.checked_mul(entry_size).ok_or("overflow")?)
            .ok_or("overflow")?;
        let (Some(name), Some(units)) = (ansi_at(b, base, 260), ansi_at(b, base + 260, 260)) else {
            break;
        };
        let (Some(data), Some(src)) = (f32_at(b, base + 1300), u32_at(b, base + 1300 + 20)) else {
            break;
        };
        let units = units.trim();
        let is_celsius = units.ends_with('C') && units.chars().count() <= 3;
        let is_temp =
            name.to_lowercase().contains("temperature") || name.to_lowercase().contains("temp");
        if !is_celsius || !is_temp {
            continue;
        }
        let (label, parent) = match src {
            0x00 => ("GPU Temperature".to_string(), "GPU".to_string()),
            0x80 => ("CPU Temperature".to_string(), "CPU".to_string()),
            0x81..=0x9F => (name.clone(), "CPU".to_string()),
            _ => continue,
        };
        out.push(RawSensor {
            source: SensorSource::MsiAfterburner,
            label,
            parent,
            celsius: f64::from(data),
        });
    }
    Ok(out)
}

/// Core Temp, memória compartilhada "CoreTempMappingObjectEx" (SDK oficial, alinhamento de 4 bytes).
/// Converte Fahrenheit e "distância até o TjMax" para °C absolutos.
pub fn parse_coretemp(b: &[u8]) -> Result<Vec<RawSensor>, String> {
    // uiLoad[256] (1024) + uiTjMax[128] (512) + uiCoreCnt + uiCPUCnt + fTemp[256] (1024) + 4 floats
    // + sCPUName[100] + ucFahrenheit + ucDeltaToTjMax.
    const TJMAX: usize = 1024;
    const CORES: usize = 1536;
    const CPUS: usize = 1540;
    const TEMP: usize = 1544;
    const NAME: usize = 2584;
    const FAHRENHEIT: usize = 2684;
    const DELTA: usize = 2685;
    let cores = u32_at(b, CORES).ok_or("bloco do Core Temp truncado")? as usize;
    let cpus = u32_at(b, CPUS).ok_or("bloco do Core Temp truncado")? as usize;
    let fahrenheit = *b.get(FAHRENHEIT).ok_or("bloco do Core Temp truncado")? == 1;
    let delta = *b.get(DELTA).ok_or("bloco do Core Temp truncado")? == 1;
    if cores == 0 || cpus == 0 || cores.saturating_mul(cpus) > 256 || cpus > 128 {
        return Err("contagem de núcleos do Core Temp inválida".into());
    }
    let name = ansi_at(b, NAME, 100).unwrap_or_default();
    let mut out = Vec::new();
    for cpu in 0..cpus {
        let tj = u32_at(b, TJMAX + cpu * 4).unwrap_or(0) as f64;
        for core in 0..cores {
            let Some(raw) = f32_at(b, TEMP + (cpu * cores + core) * 4) else {
                break;
            };
            let mut c = f64::from(raw);
            if fahrenheit {
                c = (c - 32.0) * 5.0 / 9.0;
            }
            if delta {
                // Distância até o TjMax: temperatura = TjMax - distância (TjMax também vem em °C).
                let tj_c = if fahrenheit {
                    (tj - 32.0) * 5.0 / 9.0
                } else {
                    tj
                };
                if tj_c <= 0.0 {
                    continue;
                }
                c = tj_c - c;
            }
            out.push(RawSensor {
                source: SensorSource::CoreTemp,
                label: format!("Core #{core}"),
                parent: format!("CPU {name}"),
                celsius: c,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put32(b: &mut [u8], off: usize, v: u32) {
        b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn block(readings: &[(u32, &str, &str, f64)], sensor_name: &str) -> Vec<u8> {
        let (off_s, size_s, off_r, size_r) = (44usize, 264usize, 44 + 264, 316usize);
        let mut b = vec![0u8; off_r + size_r * readings.len()];
        put32(&mut b, 0, SIGNATURE);
        put32(&mut b, 20, off_s as u32);
        put32(&mut b, 24, size_s as u32);
        put32(&mut b, 28, 1);
        put32(&mut b, 32, off_r as u32);
        put32(&mut b, 36, size_r as u32);
        put32(&mut b, 40, readings.len() as u32);
        b[off_s + 8..off_s + 8 + sensor_name.len()].copy_from_slice(sensor_name.as_bytes());
        for (i, (kind, label, unit, v)) in readings.iter().enumerate() {
            let base = off_r + i * size_r;
            put32(&mut b, base, *kind);
            b[base + 12..base + 12 + label.len()].copy_from_slice(label.as_bytes());
            b[base + 268..base + 268 + unit.len()].copy_from_slice(unit.as_bytes());
            b[base + 284..base + 292].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn reads_only_celsius_temperature_readings() {
        let b = block(
            &[
                (1, "CPU Package", "°C", 61.5),
                (1, "Ventoinha", "RPM", 900.0),
                (2, "Tensão", "V", 1.2),
                (1, "GPU Temperature", "°C", 55.0),
            ],
            "Intel Core i7",
        );
        let v = parse_hwinfo(&b).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].label, "CPU Package");
        assert_eq!(v[0].parent, "Intel Core i7");
        assert_eq!(v[0].celsius, 61.5);
    }

    #[test]
    fn ansi_degree_sign_unit_is_accepted() {
        let mut b = block(&[(1, "CPU Package", "xC", 50.0)], "x");
        let base = 44 + 264;
        b[base + 268] = 0xB0; // "°" em Windows-1252
        assert_eq!(parse_hwinfo(&b).unwrap().len(), 1);
    }

    #[test]
    fn stale_hwinfo_block_is_detected() {
        let mut b = vec![0u8; 64];
        b[12..20].copy_from_slice(&1_000i64.to_le_bytes());
        assert!(!hwinfo_is_stale(&b, 1_005, 15));
        assert!(hwinfo_is_stale(&b, 1_100, 15));
        // sem horário gravado ou bloco curto: não dá para afirmar nada
        assert!(!hwinfo_is_stale(&[0u8; 64], 1_100, 15));
        assert!(!hwinfo_is_stale(&[0u8; 4], 1_100, 15));
    }

    #[test]
    fn wrong_signature_and_truncated_blocks_are_errors() {
        assert!(parse_hwinfo(&[0u8; 100]).is_err());
        let mut b = block(&[(1, "CPU", "°C", 50.0)], "x");
        b.truncate(60);
        let v = parse_hwinfo(&b);
        assert!(v.is_err() || v.unwrap().is_empty());
    }

    #[test]
    fn random_garbage_never_panics() {
        let mut seed = 0x9e37_79b9u32;
        for len in [0usize, 1, 43, 44, 200, 4000] {
            let mut b = vec![0u8; len];
            for x in b.iter_mut() {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *x = (seed >> 24) as u8;
            }
            if len >= 4 {
                b[..4].copy_from_slice(&SIGNATURE.to_le_bytes());
            }
            let _ = parse_hwinfo(&b);
        }
    }

    #[test]
    fn afterburner_reads_gpu_and_cpu_temperature_entries_only() {
        let (hs, es) = (32usize, 1324usize);
        let mut b = vec![0u8; hs + es * 3];
        put32(&mut b, 0, 0x4D41_484D);
        put32(&mut b, 8, hs as u32);
        put32(&mut b, 12, 3);
        put32(&mut b, 16, es as u32);
        let mut entry = |i: usize, name: &str, unit: &str, v: f32, src: u32| {
            let base = hs + i * es;
            b[base..base + name.len()].copy_from_slice(name.as_bytes());
            b[base + 260..base + 260 + unit.len()].copy_from_slice(unit.as_bytes());
            b[base + 1300..base + 1304].copy_from_slice(&v.to_le_bytes());
            b[base + 1320..base + 1324].copy_from_slice(&src.to_le_bytes());
        };
        entry(0, "GPU temperature", "xC", 64.0, 0x00);
        entry(1, "Fan speed", "%", 40.0, 0x10);
        entry(2, "CPU temperature", "xC", 52.0, 0x80);
        let v = parse_afterburner(&b).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].label, "GPU Temperature");
        assert_eq!(v[1].label, "CPU Temperature");
        assert_eq!(v[1].celsius, 52.0);
    }

    #[test]
    fn afterburner_rejects_wrong_signature_and_never_panics_on_garbage() {
        assert!(parse_afterburner(&[0u8; 200]).is_err());
        let mut b = vec![0xABu8; 3000];
        b[..4].copy_from_slice(&0x4D41_484Du32.to_le_bytes());
        let _ = parse_afterburner(&b);
    }

    fn coretemp_block(
        cores: u32,
        cpus: u32,
        temps: &[f32],
        fahrenheit: u8,
        delta: u8,
        tj: u32,
    ) -> Vec<u8> {
        let mut b = vec![0u8; 3000];
        b[1024..1028].copy_from_slice(&tj.to_le_bytes());
        b[1536..1540].copy_from_slice(&cores.to_le_bytes());
        b[1540..1544].copy_from_slice(&cpus.to_le_bytes());
        for (i, t) in temps.iter().enumerate() {
            b[1544 + i * 4..1548 + i * 4].copy_from_slice(&t.to_le_bytes());
        }
        b[2584..2584 + 8].copy_from_slice(b"Ryzen 7\0");
        b[2684] = fahrenheit;
        b[2685] = delta;
        b
    }

    #[test]
    fn coretemp_absolute_celsius_fahrenheit_and_delta_to_tjmax() {
        let abs = parse_coretemp(&coretemp_block(2, 1, &[40.0, 45.0], 0, 0, 100)).unwrap();
        assert_eq!(abs.len(), 2);
        assert_eq!(abs[1].celsius, 45.0);
        let f = parse_coretemp(&coretemp_block(1, 1, &[104.0], 1, 0, 100)).unwrap();
        assert!((f[0].celsius - 40.0).abs() < 1e-6);
        // Distância 55 até um TjMax de 100 °C = 45 °C.
        let d = parse_coretemp(&coretemp_block(1, 1, &[55.0], 0, 1, 100)).unwrap();
        assert_eq!(d[0].celsius, 45.0);
        // Delta sem TjMax conhecido: descarta, não inventa.
        assert!(parse_coretemp(&coretemp_block(1, 1, &[55.0], 0, 1, 0))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn coretemp_invalid_counts_are_errors() {
        assert!(parse_coretemp(&coretemp_block(0, 1, &[], 0, 0, 100)).is_err());
        assert!(parse_coretemp(&coretemp_block(200, 2, &[], 0, 0, 100)).is_err());
        assert!(parse_coretemp(&[0u8; 100]).is_err());
    }
}

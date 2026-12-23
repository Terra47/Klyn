//! Tabela SMART no Linux, lida com o `smartctl` (smartmontools) em modo JSON. O Klyn não usa
//! driver de kernel: sem permissão o disco não responde, então a leitura comum só funciona para
//! quem já tem acesso ao dispositivo, e a leitura com administrador (pkexec) só acontece quando a
//! pessoa pede, com um único pedido de senha para todos os discos.

use crate::cmd;
use klyn_core::smart::SmartAttr;
use klyn_platform::model::{DiskHealthInfo, DiskHealthState};
use serde_json::Value;
use std::process::{Command, Stdio};

/// Marcador que separa a saída de cada disco na leitura elevada.
const MARK: &str = "@@KLYN ";

/// Roteiro fixo do `sh`: o caminho do smartctl é o primeiro argumento e os discos vêm depois.
/// Nada vindo de fora é interpretado como código.
const SCRIPT: &str =
    r#"s=$1; shift; for d; do echo "@@KLYN $d"; "$s" -j -a "$d" 2>/dev/null; done; exit 0"#;

/// Nome de bloco aceito para a leitura (sem caminhos, sem partições).
pub fn valid_device(name: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(rest) = name.strip_prefix("nvme") {
        return rest
            .split_once('n')
            .is_some_and(|(c, n)| digits(c) && digits(n));
    }
    ["sd", "vd", "hd", "xvd"].iter().any(|p| {
        name.strip_prefix(p).is_some_and(|r| {
            !r.is_empty() && r.len() <= 3 && r.bytes().all(|b| b.is_ascii_lowercase())
        })
    })
}

fn u(v: &Value) -> Option<u64> {
    v.as_u64()
}

/// Por que a leitura não trouxe tabela: permissão, ou o disco não responde ao pedido.
fn failure_note(v: &Value) -> &'static str {
    let denied = v["smartctl"]["messages"].as_array().is_some_and(|m| {
        m.iter().any(|x| {
            x["string"].as_str().is_some_and(|s| {
                s.contains("Permission denied") || s.contains("Operation not permitted")
            })
        })
    });
    if denied {
        "needsAdmin"
    } else if v["device"]["type"].as_str().is_some_and(|t| t == "scsi") {
        "notAta"
    } else {
        "unreadable"
    }
}

/// Aplica a saída JSON do smartctl ao disco. Devolve `true` se trouxe dados de saúde.
pub fn apply(info: &mut DiskHealthInfo, json: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        info.smart_note = Some("unreadable".into());
        return false;
    };
    let attrs: Vec<SmartAttr> = v["ata_smart_attributes"]["table"]
        .as_array()
        .map(|t| {
            t.iter()
                .filter_map(|a| {
                    Some(SmartAttr {
                        id: u8::try_from(u(&a["id"])?).ok()?,
                        current: u8::try_from(u(&a["value"])?).ok()?,
                        worst: u8::try_from(u(&a["worst"])?).ok()?,
                        threshold: u8::try_from(u(&a["thresh"]).unwrap_or(0)).unwrap_or(0),
                        raw: u(&a["raw"]["value"]).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let nvme = &v["nvme_smart_health_information_log"];
    let has_nvme = nvme.is_object();
    if attrs.is_empty() && !has_nvme {
        info.smart_note = Some(failure_note(&v).into());
        return false;
    }
    info.smart = attrs;
    info.smart_note = None;
    if let Some(t) = u(&v["temperature"]["current"]).or_else(|| u(&nvme["temperature"])) {
        if t > 0 && t < 125 {
            info.temperature_c = Some(t as u32);
        }
    }
    info.power_on_hours = u(&v["power_on_time"]["hours"]).or_else(|| u(&nvme["power_on_hours"]));
    if has_nvme {
        info.wear_percent = u(&nvme["percentage_used"]).map(|p| p.min(100) as u32);
        info.read_errors = u(&nvme["media_errors"]);
    }
    let warning = u(&nvme["critical_warning"]).unwrap_or(0) != 0;
    match v["smart_status"]["passed"].as_bool() {
        Some(passed) => {
            let ok = passed && !warning;
            info.predict_failure = Some(!ok);
            info.health = if ok {
                DiskHealthState::Healthy
            } else {
                DiskHealthState::Unhealthy
            };
        }
        None if warning => {
            info.predict_failure = Some(true);
            info.health = DiskHealthState::Unhealthy;
        }
        None => {}
    }
    true
}

/// Divide a saída elevada em (disco, JSON).
pub fn split_output(out: &str) -> Vec<(String, String)> {
    let mut res: Vec<(String, String)> = Vec::new();
    for line in out.lines() {
        if let Some(dev) = line.strip_prefix(MARK) {
            res.push((dev.trim().to_owned(), String::new()));
        } else if let Some((_, body)) = res.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    res
}

/// Leitura sem privilégio: só funciona se a pessoa já tem acesso ao disco.
pub fn read_plain(info: &mut DiskHealthInfo) {
    let Some(dev) = info.device.clone().filter(|d| valid_device(d)) else {
        return;
    };
    // NVMe: tenta primeiro o ioctl direto (sem `smartctl`); quando o sistema não deixa, cai no
    // caminho de sempre, sem diferença nenhuma de comportamento.
    if crate::nvme_ioctl::try_apply(info) {
        return;
    }
    if cmd::find("smartctl").is_none() {
        info.smart_note = Some("noTool".into());
        return;
    }
    let path = format!("/dev/{dev}");
    match cmd::run_lenient("smartctl", &["-j", "-a", &path], cmd::SHORT) {
        Some(o) => {
            apply(info, &o);
        }
        None => info.smart_note = Some("unreadable".into()),
    }
}

/// Uma leitura com administrador para todos os discos (um único pedido de senha).
pub fn read_privileged(disks: &mut [DiskHealthInfo]) -> Result<(), klyn_platform::PlatformError> {
    use klyn_platform::PlatformError;
    let (Some(pkexec), Some(sh), Some(smartctl)) =
        (cmd::find("pkexec"), cmd::find("sh"), cmd::find("smartctl"))
    else {
        return Err(PlatformError::Helper(
            if cmd::find("smartctl").is_none() {
                "o smartctl (pacote smartmontools) não está instalado"
            } else {
                "o pkexec (polkit) não está instalado neste sistema"
            }
            .into(),
        ));
    };
    let devs: Vec<String> = disks
        .iter()
        .filter_map(|d| d.device.clone())
        .filter(|d| valid_device(d))
        .map(|d| format!("/dev/{d}"))
        .collect();
    if devs.is_empty() {
        return Ok(());
    }
    let mut c = Command::new(pkexec);
    c.arg(sh)
        .arg("-c")
        .arg(SCRIPT)
        .arg("klyn-smart")
        .arg(smartctl)
        .args(&devs);
    if std::env::var_os("APPDIR").is_some() {
        c.env_remove("LD_LIBRARY_PATH").env_remove("LD_PRELOAD");
    }
    let out = c
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| PlatformError::Helper(format!("pkexec: {e}")))?;
    match out.status.code() {
        Some(126) => return Err(PlatformError::ElevationDeclined),
        Some(127) => {
            return Err(PlatformError::Helper(
                "não foi possível autenticar (senha errada ou sem agente do polkit na sessão)"
                    .into(),
            ))
        }
        _ => {}
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for (dev, json) in split_output(&text) {
        let name = dev.strip_prefix("/dev/").unwrap_or(&dev);
        if let Some(d) = disks.iter_mut().find(|d| d.device.as_deref() == Some(name)) {
            apply(d, &json);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blank() -> DiskHealthInfo {
        DiskHealthInfo {
            name: "x".into(),
            device: Some("sda".into()),
            media_type: None,
            bus_type: None,
            size_bytes: None,
            health: DiskHealthState::Unknown,
            temperature_c: None,
            wear_percent: None,
            power_on_hours: None,
            read_errors: None,
            write_errors: None,
            predict_failure: None,
            smart: Vec::new(),
            smart_note: None,
        }
    }

    #[test]
    fn device_names() {
        for ok in ["sda", "nvme0n1", "vdb", "sdaa"] {
            assert!(valid_device(ok), "{ok}");
        }
        for bad in [
            "sda1",
            "nvme0n1p1",
            "../sda",
            "sd",
            "loop0",
            "nvme0",
            "sda;ls",
        ] {
            assert!(!valid_device(bad), "{bad}");
        }
    }

    #[test]
    fn parses_ata() {
        let j = r#"{"smart_status":{"passed":true},"temperature":{"current":34},
        "power_on_time":{"hours":1200},
        "ata_smart_attributes":{"table":[{"id":5,"value":100,"worst":100,"thresh":10,"raw":{"value":0}},
        {"id":197,"value":100,"worst":100,"thresh":0,"raw":{"value":2}}]}}"#;
        let mut d = blank();
        assert!(apply(&mut d, j));
        assert_eq!(d.smart.len(), 2);
        assert_eq!(d.temperature_c, Some(34));
        assert_eq!(d.power_on_hours, Some(1200));
        assert_eq!(d.health, DiskHealthState::Healthy);
        assert_eq!(d.predict_failure, Some(false));
    }

    #[test]
    fn parses_nvme() {
        let j = r#"{"smart_status":{"passed":true},"nvme_smart_health_information_log":
        {"critical_warning":0,"temperature":41,"percentage_used":3,"power_on_hours":500,"media_errors":1}}"#;
        let mut d = blank();
        assert!(apply(&mut d, j));
        assert_eq!(d.wear_percent, Some(3));
        assert_eq!(d.temperature_c, Some(41));
        assert_eq!(d.read_errors, Some(1));
        let w = j.replace("\"critical_warning\":0", "\"critical_warning\":4");
        let mut d = blank();
        apply(&mut d, &w);
        assert_eq!(d.health, DiskHealthState::Unhealthy);
    }

    #[test]
    fn permission_denied_is_needs_admin() {
        let j = r#"{"smartctl":{"exit_status":2,"messages":[{"string":"Smartctl open device: /dev/sda failed: Permission denied","severity":"error"}]}}"#;
        let mut d = blank();
        assert!(!apply(&mut d, j));
        assert_eq!(d.smart_note.as_deref(), Some("needsAdmin"));
        assert!(!apply(&mut blank(), "lixo"));
    }

    #[test]
    fn splits_privileged_output() {
        let o = "@@KLYN /dev/sda\n{\"a\":1}\n@@KLYN /dev/nvme0n1\n{\"b\":2}\n";
        let r = split_output(o);
        assert_eq!(r.len(), 2);
        assert_eq!(r[1].0, "/dev/nvme0n1");
    }
}

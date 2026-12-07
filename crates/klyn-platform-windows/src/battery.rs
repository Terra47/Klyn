//! Bateria via WMI: `Win32_Battery` (carga) e, no namespace `ROOT\WMI`, capacidade projetada,
//! capacidade atual e ciclos. Somente leitura. Sem bateria devolve `None`.

use klyn_platform::model::BatteryInfo;
use klyn_platform::{BatterySource, PlatformError};
use serde::Deserialize;
use wmi::WMIConnection;

#[derive(Debug, Default)]
pub struct WindowsBattery;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Win32Battery {
    estimated_charge_remaining: Option<u16>,
    battery_status: Option<u16>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Designed {
    designed_capacity: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Full {
    full_charged_capacity: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Cycles {
    cycle_count: Option<u32>,
}

fn collect() -> Result<Option<BatteryInfo>, PlatformError> {
    let _lock = crate::com::lock();
    let wmi = WMIConnection::new()
        .map_err(|e| PlatformError::Os(format!("não foi possível abrir o WMI: {e}")))?;
    let batteries: Vec<Win32Battery> = wmi
        .raw_query("SELECT EstimatedChargeRemaining, BatteryStatus FROM Win32_Battery")
        .map_err(|e| PlatformError::Os(format!("consulta da bateria falhou: {e}")))?;
    let Some(b) = batteries.into_iter().next() else {
        return Ok(None);
    };
    // Dados de capacidade são opcionais (nem todo equipamento expõe).
    let (mut design, mut full, mut cycles) = (None, None, None);
    if let Ok(w) = WMIConnection::with_namespace_path(r"ROOT\WMI") {
        design = w
            .raw_query::<Designed>("SELECT DesignedCapacity FROM BatteryStaticData")
            .ok()
            .and_then(|v| v.into_iter().next())
            .and_then(|d| d.designed_capacity);
        full = w
            .raw_query::<Full>("SELECT FullChargedCapacity FROM BatteryFullChargedCapacity")
            .ok()
            .and_then(|v| v.into_iter().next())
            .and_then(|d| d.full_charged_capacity);
        cycles = w
            .raw_query::<Cycles>("SELECT CycleCount FROM BatteryCycleCount")
            .ok()
            .and_then(|v| v.into_iter().next())
            .and_then(|d| d.cycle_count)
            // 0 costuma significar "não informado".
            .filter(|c| *c > 0);
    }
    Ok(Some(BatteryInfo {
        charge_percent: b
            .estimated_charge_remaining
            .filter(|c| *c <= 100)
            .map(u32::from),
        // 2 = ligada na tomada (descarregando é 1); 6-9 = carregando.
        charging: b.battery_status.map(|s| matches!(s, 6..=9)),
        design_mwh: design.filter(|d| *d > 0).map(u64::from),
        full_charge_mwh: full.filter(|d| *d > 0).map(u64::from),
        cycle_count: cycles,
    }))
}

impl BatterySource for WindowsBattery {
    fn battery(&self) -> klyn_platform::Result<Option<BatteryInfo>> {
        std::thread::spawn(collect)
            .join()
            .map_err(|_| PlatformError::Os("falha interna ao consultar a bateria".into()))?
    }
}

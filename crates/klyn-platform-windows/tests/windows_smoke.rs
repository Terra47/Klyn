#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Diagnóstico: roda cada leitor somente leitura no Windows de verdade e imprime o resultado.
//! Falha quando um leitor devolve erro (o que a pessoa veria como "indisponível" ou tela vazia).

use klyn_platform::{
    AppInventory, BatterySource, DiskHealthSource, EventLogSource, GpuSource, HardwareSource,
    ProcessSource, ServiceControl, StartupRegistry,
};
use klyn_platform_windows::{
    WindowsApps, WindowsBattery, WindowsDiskHealth, WindowsEventLog, WindowsGpu, WindowsHardware,
    WindowsProcesses, WindowsServices, WindowsStartup,
};

#[test]
fn every_reader_runs_and_reports() {
    let mut failures: Vec<String> = Vec::new();
    macro_rules! check {
        ($name:expr, $call:expr) => {
            match $call {
                Ok(v) => eprintln!("[OK] {}: {:?}", $name, summarize(&format!("{v:?}"))),
                Err(e) => {
                    eprintln!("[ERRO] {}: {e}", $name);
                    failures.push(format!("{}: {e}", $name));
                }
            }
        };
    }
    check!("gpu", WindowsGpu.gpu_usage());
    check!("hardware", WindowsHardware::default().hardware());
    check!("discos", WindowsDiskHealth.disk_health());
    check!("bateria", WindowsBattery.battery());
    check!("eventos", WindowsEventLog.critical_events());
    check!("processos", WindowsProcesses.processes().map(|v| v.len()));
    check!("servicos", WindowsServices.services().map(|v| v.len()));
    check!(
        "inicializacao",
        WindowsStartup.startup_items().map(|v| v.len())
    );
    check!("apps", WindowsApps.installed_apps().map(|v| v.len()));
    assert!(failures.is_empty(), "leitores com erro: {failures:#?}");
}

fn summarize(s: &str) -> String {
    s.chars().take(600).collect()
}

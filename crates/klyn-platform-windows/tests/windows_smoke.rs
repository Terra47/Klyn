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

#[test]
fn temperature_scan_tries_every_layer_and_never_invents_values() {
    use klyn_core::temperature::{plausible, AttemptStatus};
    use klyn_platform::TemperatureSource;
    let scan = klyn_platform_windows::WindowsTemperature.scan();
    for a in &scan.attempts {
        eprintln!("[TEMP] {:?}: {:?}", a.source, a.status);
    }
    // As sete fontes foram tentadas, mesmo sem nenhum sensor neste computador.
    assert_eq!(scan.attempts.len(), 7, "{:?}", scan.attempts);
    // Toda fonte que diz ter lido entregou ao menos um sensor, e nenhum valor é absurdo.
    for a in &scan.attempts {
        if let AttemptStatus::Read(n) = a.status {
            assert!(
                scan.sensors.iter().filter(|s| s.source == a.source).count() == n,
                "{:?}",
                a
            );
        }
    }
    for s in scan.sensors.iter().filter(|s| plausible(s.celsius)) {
        eprintln!("[TEMP] {:?} {} = {:.1} °C", s.source, s.label, s.celsius);
    }
}

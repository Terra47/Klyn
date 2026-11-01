//! Teste de integração: só roda no Windows (runner do CI), contra o PDH real.
#![cfg(windows)]

use klyn_core::Availability;
use klyn_platform::SystemMetrics;
use klyn_platform_windows::WindowsMetrics;
use std::{thread::sleep, time::Duration};

#[test]
fn cpu_usage_is_measured_and_within_bounds() {
    let metrics = WindowsMetrics::new().expect("PDH deve abrir no Windows");
    sleep(Duration::from_millis(1000));
    let m = metrics.cpu_usage().expect("leitura de CPU");
    match m.value {
        Availability::Measured(v) => assert!((0.0..=100.0).contains(&v), "fora do intervalo: {v}"),
        Availability::Unavailable { reason } => panic!("CPU indisponível: {reason}"),
    }
    assert!(
        m.window.millis() >= 900,
        "janela deveria refletir o intervalo real"
    );
}

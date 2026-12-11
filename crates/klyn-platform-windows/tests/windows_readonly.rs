#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use klyn_platform::model::Access;
use klyn_platform::{
    AppInventory, FileSystemScanner, GpuSource, HardwareSource, MemoryDetailSource, ProcessSource,
    ServiceControl, StartupRegistry, SystemMetrics,
};
use klyn_platform_windows::{
    WindowsApps, WindowsGpu, WindowsHardware, WindowsMemoryDetail, WindowsMetrics,
    WindowsProcesses, WindowsScanner, WindowsServices, WindowsStartup,
};

#[test]
fn memory_is_plausible() {
    let m = WindowsMetrics::new().unwrap().memory().unwrap();
    assert!(m.total_bytes > 0);
    assert!(m.used_bytes <= m.total_bytes);
}

#[test]
fn uptime_is_positive() {
    assert!(WindowsMetrics::new().unwrap().uptime().unwrap().seconds > 0);
}

#[test]
fn volumes_include_the_system_drive() {
    let v = WindowsMetrics::new().unwrap().volumes().unwrap();
    assert!(v.iter().any(|v| v.is_system));
    assert!(v.iter().all(|v| v.free_bytes <= v.total_bytes));
}

#[test]
fn process_list_contains_this_test_and_marks_denied_explicitly() {
    let list = WindowsProcesses.processes().unwrap();
    let me = list.iter().find(|p| p.pid == std::process::id()).unwrap();
    assert!(matches!(me.path, Access::Available(_)));
    // Processos protegidos devem aparecer como "negado", nunca com valor inventado.
    for p in &list {
        if let Access::Available(ws) = &p.working_set_bytes {
            assert!(*ws > 0, "{} com working set zero", p.image_name);
        }
    }
}

#[test]
fn services_are_listed_with_start_mode() {
    let list = WindowsServices.services().unwrap();
    assert!(!list.is_empty());
}

#[test]
fn apps_and_startup_do_not_fail() {
    WindowsApps.installed_apps().unwrap();
    WindowsStartup.startup_items().unwrap();
}

#[test]
fn scanner_reports_junction_as_link_and_does_not_follow_it() {
    // O TEMP do runner usa nome curto 8.3 (RUNNER~1), que a política recusa de propósito:
    // resolvemos para o nome completo antes.
    let canon = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let temp = std::path::PathBuf::from(canon.to_string_lossy().trim_start_matches(r"\\?\"));
    let base = temp.join(format!("klyn-scan-{}", std::process::id()));
    let target = base.join("alvo");
    let link = base.join("junction");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::write(target.join("dentro.txt"), b"x").unwrap();
    let ok = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&target)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "mklink /J falhou");

    let entries = WindowsScanner.list_dir(base.to_str().unwrap()).unwrap();
    let j = entries.iter().find(|e| e.name == "junction").unwrap();
    assert!(j.is_link);
    assert!(!j.is_dir, "a junction não pode ser tratada como diretório");
    let _ = std::fs::remove_dir(&link);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn scanner_rejects_unc_paths() {
    assert!(WindowsScanner.list_dir(r"\\servidor\share").is_err());
}

#[test]
fn hardware_reports_at_least_one_cpu() {
    let h = WindowsHardware::default().hardware().unwrap();
    assert!(!h.cpus.is_empty());
}

#[test]
fn gpu_usage_does_not_fail() {
    // Pode ser Unavailable (VM sem GPU), mas nunca erro.
    WindowsGpu.gpu_usage().unwrap();
}

#[test]
fn memory_detail_is_coherent() {
    let d = WindowsMemoryDetail.memory_detail().unwrap();
    assert!(d.physical_total_bytes > 0);
    assert!(d.available_bytes <= d.physical_total_bytes);
    assert!(d.commit_limit_bytes >= d.commit_total_bytes);
    assert!(d
        .commit_peak_bytes
        .is_some_and(|p| p >= d.commit_total_bytes));
    // Estrito: contadores que não funcionam aqui também não funcionam para a pessoa.
    // A mensagem mostra o motivo exato devolvido pelo Windows.
    eprintln!("detalhe de memória: {d:#?}");
    for (name, v) in [
        ("standby", &d.standby_bytes),
        ("modificada", &d.modified_bytes),
        ("livre", &d.free_bytes),
        ("comprimida", &d.compressed_bytes),
    ] {
        match v {
            Access::Available(b) => assert!(*b <= d.physical_total_bytes, "{name} maior que a RAM"),
            other => panic!("{name} indisponível: {other:?}"),
        }
    }
    match &d.pages_input_per_sec {
        Access::Available(rate) => assert!(*rate >= 0.0),
        other => panic!("leituras da paginação indisponíveis: {other:?}"),
    }
}

#[test]
fn startup_items_include_task_scheduler_without_failing() {
    // Pode não haver tarefas de logon no runner; o que importa é não falhar nem travar.
    let items = WindowsStartup.startup_items().unwrap();
    for t in items
        .iter()
        .filter(|i| matches!(i.source, klyn_platform::model::StartupSource::ScheduledTask))
    {
        assert!(t.id.starts_with("task:"));
    }
}

#[test]
fn installed_apps_with_msix_are_named() {
    let apps = WindowsApps.installed_apps().unwrap();
    assert!(apps.iter().all(|a| !a.name.is_empty()));
}

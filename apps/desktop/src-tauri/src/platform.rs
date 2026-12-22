//! Escolhe o adaptador de sistema da plataforma atual.

#[cfg(not(windows))]
use klyn_core::Metric;
#[cfg(not(windows))]
use klyn_platform::model::{MemoryInfo, UptimeInfo, VolumeInfo};
use klyn_platform::{
    AppInventory, FileSystemScanner, GpuSource, MemoryDetailSource, PlatformError, ProcessSource,
    QuarantineFs, SystemMetrics,
};

#[cfg(windows)]
pub fn system_metrics() -> Result<Box<dyn SystemMetrics>, PlatformError> {
    Ok(Box::new(klyn_platform_windows::WindowsMetrics::new()?))
}

#[cfg(target_os = "linux")]
pub fn system_metrics() -> Result<Box<dyn SystemMetrics>, PlatformError> {
    Ok(Box::new(klyn_platform_linux::LinuxMetrics::new()?))
}

/// Em plataformas ainda sem adaptador, a leitura falha de forma explícita, sem valores simulados.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn system_metrics() -> Result<Box<dyn SystemMetrics>, PlatformError> {
    Ok(Box::new(Unsupported))
}

#[cfg(not(windows))]
#[cfg_attr(target_os = "linux", allow(dead_code))]
struct Unsupported;

#[cfg(not(windows))]
impl SystemMetrics for Unsupported {
    fn cpu_usage(&self) -> Result<Metric, PlatformError> {
        Err(PlatformError::Unsupported(
            "leitura de CPU nesta plataforma",
        ))
    }

    fn memory(&self) -> Result<MemoryInfo, PlatformError> {
        Err(PlatformError::Unsupported(
            "leitura de memória nesta plataforma",
        ))
    }

    fn uptime(&self) -> Result<UptimeInfo, PlatformError> {
        Err(PlatformError::Unsupported("tempo ligado nesta plataforma"))
    }

    fn volumes(&self) -> Result<Vec<VolumeInfo>, PlatformError> {
        Err(PlatformError::Unsupported("volumes nesta plataforma"))
    }
}

/// Bateria (somente leitura).
#[cfg(windows)]
pub fn battery_source() -> Box<dyn klyn_platform::BatterySource> {
    Box::new(klyn_platform_windows::WindowsBattery)
}

#[cfg(target_os = "linux")]
pub fn battery_source() -> Box<dyn klyn_platform::BatterySource> {
    Box::new(klyn_platform_linux::LinuxBattery)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn battery_source() -> Box<dyn klyn_platform::BatterySource> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl klyn_platform::BatterySource for Unsupported {
    fn battery(&self) -> Result<Option<klyn_platform::model::BatteryInfo>, PlatformError> {
        Err(PlatformError::Unsupported("bateria nesta plataforma"))
    }
}

/// Eventos críticos e de erro do Log de Eventos (somente leitura).
#[cfg(windows)]
pub fn event_log_source() -> Box<dyn klyn_platform::EventLogSource> {
    Box::new(klyn_platform_windows::WindowsEventLog)
}

#[cfg(target_os = "linux")]
pub fn event_log_source() -> Box<dyn klyn_platform::EventLogSource> {
    Box::new(klyn_platform_linux::LinuxJournal)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn event_log_source() -> Box<dyn klyn_platform::EventLogSource> {
    Box::new(Unsupported)
}

#[cfg(not(any(windows, target_os = "linux")))]
impl klyn_platform::EventLogSource for Unsupported {
    fn critical_events(&self) -> Result<Vec<klyn_platform::model::EventRecord>, PlatformError> {
        Err(PlatformError::Unsupported(
            "log de eventos nesta plataforma",
        ))
    }
}

/// Saúde dos discos físicos (somente leitura).
#[cfg(windows)]
pub fn disk_health_source() -> Box<dyn klyn_platform::DiskHealthSource> {
    Box::new(klyn_platform_windows::WindowsDiskHealth)
}

#[cfg(target_os = "linux")]
pub fn disk_health_source() -> Box<dyn klyn_platform::DiskHealthSource> {
    Box::new(klyn_platform_linux::LinuxDiskHealth)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn disk_health_source() -> Box<dyn klyn_platform::DiskHealthSource> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl klyn_platform::DiskHealthSource for Unsupported {
    fn disk_health(&self) -> Result<Vec<klyn_platform::model::DiskHealthInfo>, PlatformError> {
        Err(PlatformError::Unsupported(
            "saúde dos discos nesta plataforma",
        ))
    }
}

/// Descrição do equipamento. O adaptador guarda o resultado em cache (o WMI é lento), então
/// existe uma única instância para o processo todo.
#[cfg(windows)]
pub fn hardware_source() -> &'static dyn klyn_platform::HardwareSource {
    static SOURCE: std::sync::OnceLock<klyn_platform_windows::WindowsHardware> =
        std::sync::OnceLock::new();
    SOURCE.get_or_init(klyn_platform_windows::WindowsHardware::default)
}

#[cfg(target_os = "linux")]
pub fn hardware_source() -> &'static dyn klyn_platform::HardwareSource {
    static SOURCE: std::sync::OnceLock<klyn_platform_linux::LinuxHardware> =
        std::sync::OnceLock::new();
    SOURCE.get_or_init(klyn_platform_linux::LinuxHardware::default)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn hardware_source() -> &'static dyn klyn_platform::HardwareSource {
    &Unsupported
}

#[cfg(not(windows))]
impl klyn_platform::HardwareSource for Unsupported {
    fn hardware(&self) -> Result<klyn_platform::model::HardwareInfo, PlatformError> {
        Err(PlatformError::Unsupported(
            "descrição do equipamento nesta plataforma",
        ))
    }
}

#[cfg(windows)]
pub fn gpu_source() -> Box<dyn GpuSource> {
    Box::new(klyn_platform_windows::WindowsGpu)
}

#[cfg(target_os = "linux")]
pub fn gpu_source() -> Box<dyn GpuSource> {
    Box::new(klyn_platform_linux::LinuxGpu)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn gpu_source() -> Box<dyn GpuSource> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl GpuSource for Unsupported {
    fn gpu_usage(&self) -> Result<klyn_platform::model::GpuUsage, PlatformError> {
        Err(PlatformError::Unsupported(
            "leitura de GPU nesta plataforma",
        ))
    }
}

#[cfg(windows)]
pub fn memory_detail_source() -> Box<dyn MemoryDetailSource> {
    Box::new(klyn_platform_windows::WindowsMemoryDetail)
}

#[cfg(target_os = "linux")]
pub fn memory_detail_source() -> Box<dyn MemoryDetailSource> {
    Box::new(klyn_platform_linux::LinuxMemoryDetail)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn memory_detail_source() -> Box<dyn MemoryDetailSource> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl MemoryDetailSource for Unsupported {
    fn memory_detail(&self) -> Result<klyn_platform::model::MemoryDetail, PlatformError> {
        Err(PlatformError::Unsupported(
            "memória em detalhe nesta plataforma",
        ))
    }
}

#[cfg(windows)]
pub fn process_source() -> Box<dyn ProcessSource> {
    Box::new(klyn_platform_windows::WindowsProcesses)
}

#[cfg(target_os = "linux")]
pub fn process_source() -> Box<dyn ProcessSource> {
    Box::new(klyn_platform_linux::LinuxProcesses)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn process_source() -> Box<dyn ProcessSource> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl ProcessSource for Unsupported {
    fn processes(&self) -> Result<Vec<klyn_platform::model::ProcessInfo>, PlatformError> {
        Err(PlatformError::Unsupported(
            "lista de processos nesta plataforma",
        ))
    }
}

/// Política com o contexto deste usuário e deste processo.
#[cfg(windows)]
pub fn policy() -> klyn_core::policy::Policy {
    let current_user = std::env::var_os("USERPROFILE")
        .and_then(|p| {
            std::path::Path::new(&p)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .or_else(|| std::env::var("USERNAME").ok())
        .unwrap_or_default();
    klyn_core::policy::Policy::new(klyn_core::policy::PolicyContext {
        current_user,
        own_pid: std::process::id(),
    })
}

/// Política com o contexto deste usuário e deste processo (Linux: pasta pessoal real).
#[cfg(not(windows))]
pub fn policy() -> klyn_core::policy::Policy {
    let home = std::env::var("HOME").ok().filter(|h| h.starts_with('/'));
    let current_user = home
        .as_deref()
        .and_then(|h| std::path::Path::new(h).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_default();
    let policy = klyn_core::policy::Policy::new(klyn_core::policy::PolicyContext {
        current_user,
        own_pid: std::process::id(),
    });
    match home {
        Some(h) => policy.with_home(&h),
        None => policy,
    }
}

/// Executa um item de plano de encerramento, revalidando. Sem elevação.
#[cfg(windows)]
pub fn execute_end_process(
    item: &klyn_core::plan::PlanItem,
    policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    use klyn_core::plan::{FailureKind, ItemStatus, Operation};
    match &item.operation {
        Operation::EndProcess { pid, image_name } => {
            klyn_platform_windows::end_process_safely(*pid, image_name, policy)
        }
        _ => ItemStatus::Failed {
            kind: FailureKind::Other,
            detail: Some("operação inesperada".into()),
        },
    }
}

/// Sem adaptador: falha explícita, nunca sucesso simulado.
#[cfg(target_os = "linux")]
pub fn execute_end_process(
    item: &klyn_core::plan::PlanItem,
    policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    use klyn_core::plan::{FailureKind, ItemStatus, Operation};
    match &item.operation {
        Operation::EndProcess { pid, image_name } => {
            klyn_platform_linux::session::end_process_safely(*pid, image_name, policy)
        }
        _ => ItemStatus::Failed {
            kind: FailureKind::Other,
            detail: Some("operação inesperada".into()),
        },
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn execute_end_process(
    _item: &klyn_core::plan::PlanItem,
    _policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    klyn_core::plan::ItemStatus::Failed {
        kind: klyn_core::plan::FailureKind::Other,
        detail: Some("encerrar processos não é suportado nesta plataforma".into()),
    }
}

#[cfg(windows)]
pub fn file_scanner() -> Box<dyn FileSystemScanner> {
    Box::new(klyn_platform_windows::WindowsScanner)
}

#[cfg(target_os = "linux")]
pub fn file_scanner() -> Box<dyn FileSystemScanner> {
    Box::new(klyn_platform_linux::LinuxScanner)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn file_scanner() -> Box<dyn FileSystemScanner> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl FileSystemScanner for Unsupported {
    fn list_dir(&self, _path: &str) -> Result<Vec<klyn_platform::model::DirEntry>, PlatformError> {
        Err(PlatformError::Unsupported(
            "leitura de pastas nesta plataforma",
        ))
    }
}

pub fn quarantine_fs() -> Box<dyn QuarantineFs> {
    Box::new(klyn_platform::DiskQuarantine)
}

#[cfg(windows)]
pub fn app_inventory() -> Box<dyn AppInventory> {
    Box::new(klyn_platform_windows::WindowsApps)
}

#[cfg(target_os = "linux")]
pub fn app_inventory() -> Box<dyn AppInventory> {
    Box::new(klyn_platform_linux::LinuxApps)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn app_inventory() -> Box<dyn AppInventory> {
    Box::new(Unsupported)
}

#[cfg(not(windows))]
impl AppInventory for Unsupported {
    fn installed_apps(&self) -> Result<Vec<klyn_platform::model::InstalledApp>, PlatformError> {
        Err(PlatformError::Unsupported(
            "lista de aplicativos nesta plataforma",
        ))
    }
}

/// Execução elevada (UAC por plano) pelo auxiliar `klyn-helper`.
#[cfg(windows)]
pub fn elevation() -> Box<dyn klyn_platform::Elevation> {
    Box::new(klyn_platform_windows::WindowsElevation)
}

#[cfg(target_os = "linux")]
pub fn elevation() -> Box<dyn klyn_platform::Elevation> {
    Box::new(klyn_platform_linux::LinuxElevation)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn elevation() -> Box<dyn klyn_platform::Elevation> {
    struct NoElevation;
    impl klyn_platform::Elevation for NoElevation {
        fn execute(
            &self,
            _plan: &klyn_core::plan::ApprovedPlan,
            _strongly_confirmed: &[u32],
        ) -> Result<klyn_core::plan::PlanResult, PlatformError> {
            Err(PlatformError::Unsupported(
                "execução elevada nesta plataforma",
            ))
        }
    }
    Box::new(NoElevation)
}

/// Apaga de vez (sem administrador), sem seguir links, conferindo o alvo pelo handle.
#[cfg(windows)]
pub fn delete_path(path: &str, policy: &klyn_core::policy::Policy) -> klyn_core::plan::ItemStatus {
    klyn_platform_windows::delete_path_safely(path, policy)
}

#[cfg(target_os = "linux")]
pub fn delete_path(path: &str, policy: &klyn_core::policy::Policy) -> klyn_core::plan::ItemStatus {
    klyn_platform_linux::delete_path_safely(path, policy)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn delete_path(
    _path: &str,
    _policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    klyn_core::plan::ItemStatus::Failed {
        kind: klyn_core::plan::FailureKind::Other,
        detail: Some("exclusão não é suportada nesta plataforma".into()),
    }
}

/// Envia para a Lixeira do Windows (sem links, política revalidada).
#[cfg(windows)]
pub fn recycle_path(path: &str, policy: &klyn_core::policy::Policy) -> klyn_core::plan::ItemStatus {
    klyn_platform_windows::recycle_path_safely(path, policy)
}

#[cfg(target_os = "linux")]
pub fn recycle_path(path: &str, policy: &klyn_core::policy::Policy) -> klyn_core::plan::ItemStatus {
    klyn_platform_linux::recycle_path_safely(path, policy)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn recycle_path(
    _path: &str,
    _policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    klyn_core::plan::ItemStatus::Failed {
        kind: klyn_core::plan::FailureKind::Other,
        detail: Some("Lixeira não é suportada nesta plataforma".into()),
    }
}

/// Itens de inicialização (Run, pastas Startup, Agendador), só leitura.
#[cfg(windows)]
pub fn startup_registry() -> Box<dyn klyn_platform::StartupRegistry> {
    Box::new(klyn_platform_windows::WindowsStartup)
}

#[cfg(target_os = "linux")]
pub fn startup_registry() -> Box<dyn klyn_platform::StartupRegistry> {
    Box::new(klyn_platform_linux::LinuxStartup)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn startup_registry() -> Box<dyn klyn_platform::StartupRegistry> {
    struct NoStartup;
    impl klyn_platform::StartupRegistry for NoStartup {
        fn startup_items(&self) -> Result<Vec<klyn_platform::model::StartupItem>, PlatformError> {
            Err(PlatformError::Unsupported(
                "itens de inicialização nesta plataforma",
            ))
        }
    }
    Box::new(NoStartup)
}

/// Ativa/desativa um item de inicialização do usuário (StartupApproved, sem administrador).
#[cfg(windows)]
pub fn set_startup_enabled(item_id: &str, enabled: bool) -> klyn_core::plan::ItemStatus {
    klyn_platform_windows::set_startup_enabled(item_id, enabled)
}

#[cfg(target_os = "linux")]
pub fn set_startup_enabled(item_id: &str, enabled: bool) -> klyn_core::plan::ItemStatus {
    klyn_platform_linux::set_startup_enabled(item_id, enabled)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn set_startup_enabled(_item_id: &str, _enabled: bool) -> klyn_core::plan::ItemStatus {
    klyn_core::plan::ItemStatus::Failed {
        kind: klyn_core::plan::FailureKind::Other,
        detail: Some("inicialização não é suportada nesta plataforma".into()),
    }
}

/// Desinstala um app pelo desinstalador do programa ou pela remoção de pacote do Windows.
#[cfg(windows)]
pub fn uninstall_app(
    app_id: &str,
    display_name: &str,
    policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    klyn_platform_windows::uninstall_app_safely(app_id, display_name, policy)
}

/// Remove um aplicativo. Flatpak e Snap pedem a autorização ao próprio sistema (polkit);
/// pacotes da distribuição passam pelo auxiliar elevado, depois de revalidar o plano.
#[cfg(target_os = "linux")]
pub fn uninstall_app(
    app_id: &str,
    display_name: &str,
    policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    use klyn_core::plan::{FailureKind, ItemStatus, Operation, Plan, PlanId, PlanItem};
    let failed = |detail: String| ItemStatus::Failed {
        kind: FailureKind::Other,
        detail: Some(detail),
    };
    let operation = Operation::UninstallApp {
        app_id: app_id.to_owned(),
        display_name: display_name.to_owned(),
    };
    let plan = match Plan::new(PlanId(1), vec![PlanItem { id: 1, operation }]) {
        Ok(p) => p,
        Err(e) => return failed(e.to_string()),
    };
    let approved = match plan.approve(policy, &[1]) {
        Ok(a) => a,
        Err(e) => {
            return ItemStatus::Failed {
                kind: FailureKind::PolicyDenied,
                detail: Some(e.to_string()),
            }
        }
    };
    if app_id.starts_with("flatpak:") || app_id.starts_with("snap:") {
        return klyn_platform_linux::admin::remove_package(app_id);
    }
    match elevation().execute(&approved, &[1]) {
        Ok(result) => result
            .items()
            .first()
            .map_or_else(|| failed("sem resultado".into()), |o| o.status.clone()),
        Err(PlatformError::ElevationDeclined) => ItemStatus::Failed {
            kind: FailureKind::AccessDenied,
            detail: Some("a autorização foi recusada".into()),
        },
        Err(e) => failed(e.to_string()),
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn uninstall_app(
    _app_id: &str,
    _display_name: &str,
    _policy: &klyn_core::policy::Policy,
) -> klyn_core::plan::ItemStatus {
    klyn_core::plan::ItemStatus::Failed {
        kind: klyn_core::plan::FailureKind::Other,
        detail: Some("desinstalar apps não é suportado nesta plataforma".into()),
    }
}

/// Serviços do sistema (leitura).
#[cfg(windows)]
pub fn service_control() -> Box<dyn klyn_platform::ServiceControl> {
    Box::new(klyn_platform_windows::WindowsServices)
}

#[cfg(target_os = "linux")]
pub fn service_control() -> Box<dyn klyn_platform::ServiceControl> {
    Box::new(klyn_platform_linux::LinuxServices)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn service_control() -> Box<dyn klyn_platform::ServiceControl> {
    struct NoServices;
    impl klyn_platform::ServiceControl for NoServices {
        fn services(&self) -> Result<Vec<klyn_platform::model::ServiceInfo>, PlatformError> {
            Err(PlatformError::Unsupported("serviços nesta plataforma"))
        }
    }
    Box::new(NoServices)
}

/// PIDs com janela visível agora.
#[cfg(windows)]
pub fn visible_window_pids() -> Result<std::collections::HashSet<u32>, String> {
    klyn_platform_windows::visible_window_pids()
}

/// No Linux a lista fechada só tem serviços de indexação, que nunca têm janela.
#[cfg(not(windows))]
pub fn visible_window_pids() -> Result<std::collections::HashSet<u32>, String> {
    #[cfg(target_os = "linux")]
    {
        Ok(std::collections::HashSet::new())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("Liberar memória não está disponível neste sistema".into())
    }
}

/// Leitor de temperaturas (NVML, HWiNFO, LibreHardwareMonitor, zonas térmicas).
#[cfg(windows)]
pub fn temperature_source() -> Option<Box<dyn klyn_platform::TemperatureSource>> {
    Some(Box::new(klyn_platform_windows::WindowsTemperature))
}

#[cfg(target_os = "linux")]
pub fn temperature_source() -> Option<Box<dyn klyn_platform::TemperatureSource>> {
    Some(Box::new(klyn_platform_linux::LinuxTemperature))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn temperature_source() -> Option<Box<dyn klyn_platform::TemperatureSource>> {
    None
}

/// Depois de uma limpeza: no Linux, esvaziar a Lixeira deixa em `Trash/info` os registros dos
/// itens que já não existem; esta chamada os remove. Nos outros sistemas não faz nada.
pub fn after_cleanup(category: &str) {
    #[cfg(target_os = "linux")]
    if category == "trash" {
        let _ = klyn_platform_linux::prune_orphan_trashinfo();
    }
    #[cfg(not(target_os = "linux"))]
    let _ = category;
}

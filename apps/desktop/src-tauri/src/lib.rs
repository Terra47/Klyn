//! Shell Tauri do Klyn: apenas comandos e eventos finos sobre o núcleo.

mod auto_clean;
mod bg_alerts;
mod dto;
mod focus;
mod game_session;
mod gpuproc;
mod io;
mod mangohud;
mod overlay;
mod platform;
mod procactions;
mod tray;

use dto::{
    ActivityDto, AutoCleanDto, AutoCleanInputDto, AutoCleanLastDto, AutoCleanPreviewDto,
    BatteryDto, CleanupCandidateDto, CleanupCategoryDto, CleanupItemResultDto,
    CleanupReviewItemDto, CleanupRunDto, CpuSample, DiskHealthDto, EndOutcomeDto, EndReviewDto,
    EventGroupDto, FileHitDto, FindingDto, GpuDto, HardwareDto, InstalledAppDto, MemoryDetailDto,
    MemoryDto, ProcessDto, QuarantineItemDto, Reading, ReliefCandidateDto, ReliefItemDto,
    ReliefResultDto, ResidueDto, ScanReportDto, ScanRequestDto, ScanStatusDto, SearchQueryDto,
    SearchResultDto, SearchStatusDto, ServiceDto, Snapshot, StartupImpactDto, StartupItemDto,
    StorageStatusDto, TemperatureDto, UninstallReviewDto, UsageReportDto, VolumeDto,
};
use klyn_core::findings::{disk_almost_full, SustainedTracker, HIGH_USAGE_PERCENT, SUSTAINED_MS};
use klyn_core::history::MinuteAggregator;
use klyn_core::quarantine::QuarantineRetention;
use klyn_services::storage::{scan_usage, ScanProgress};
use klyn_services::{PlanIds, ProcessService};
use klyn_store::Store;
use specta_typescript::Typescript;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::{Emitter, Manager, State};
use tauri_specta::{collect_commands, Builder};

/// Intervalo entre amostras com a janela visível.
const VISIBLE_INTERVAL: Duration = Duration::from_millis(1000);
/// Intervalo entre amostras com a janela minimizada ou oculta.
const HIDDEN_INTERVAL: Duration = Duration::from_millis(5000);

/// Estado compartilhado: se a janela está visível (controla a frequência de amostragem).
#[derive(Clone)]
struct SamplingState {
    visible: Arc<AtomicBool>,
}

/// Diário de operações. Se não abrir, nenhuma alteração é feita: sem diário, sem ação.
struct JournalState(Mutex<Result<Store, String>>);

/// Serializa as alterações que pedem elevação (UAC). Não é o diário: quem sai do app nunca espera por ele.
static ELEVATED_OPS: Mutex<()> = Mutex::new(());

/// Confere que o diário abriu, sem mantê-lo travado: sem diário, sem ação.
fn ensure_journal_open(journal: &JournalState) -> Result<(), String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "diário indisponível".to_owned())?;
    guard
        .as_ref()
        .map(|_| ())
        .map_err(|e| format!("diário indisponível; nada foi alterado ({e})"))
}

/// Grava a operação no diário, travando só pelo tempo da gravação.
fn record_in_journal(
    journal: &JournalState,
    approved: &klyn_core::plan::ApprovedPlan,
    result: &klyn_core::plan::PlanResult,
) -> bool {
    match journal.0.lock() {
        Ok(mut guard) => guard.as_mut().is_ok_and(|store| {
            store
                .journal_record(approved, result, now_ms() as i64)
                .is_ok()
        }),
        Err(_) => false,
    }
}

/// Gerador de ids de plano deste processo.
#[derive(Default)]
struct Plans(PlanIds);

/// Leituras anteriores de CPU por processo, para calcular o percentual entre duas chamadas.
#[derive(Default)]
struct ProcessCpu(Mutex<ProcessCpuState>);

#[derive(Default)]
struct ProcessCpuState {
    tracker: klyn_core::process_cpu::ProcessCpuTracker,
    diagnostics: klyn_core::process_cpu::ProcessDiagnostics,
    growth: klyn_core::memory_trend::GrowthTracker,
}

/// Pasta da quarentena do Klyn (dentro dos dados do app).
struct QuarantineDir(String);

/// Chave da configuração do prazo da quarentena.
const QUARANTINE_KEY: &str = "quarantine_retention";
/// Chave do destino da limpeza (quarentena ou exclusão permanente).
const DESTINATION_KEY: &str = "cleanup_destination";

/// Análise de espaço em andamento ou a última concluída. Só uma por vez.
#[derive(Default)]
struct StorageScan(Mutex<StorageScanState>);

#[derive(Default)]
struct StorageScanState {
    root: Option<String>,
    running: bool,
    cancel: Arc<AtomicBool>,
    progress: Arc<ScanProgress>,
    report: Option<UsageReportDto>,
}

/// Pesquisa de arquivos em andamento ou a última concluída. Uma por vez.
#[derive(Default)]
struct FileSearch(Mutex<FileSearchState>);

#[derive(Default)]
struct FileSearchState {
    running: bool,
    control: Arc<klyn_services::walk::Control>,
    progress: Arc<ScanProgress>,
    result: Option<SearchResultDto>,
}

/// Varredura em andamento ou a última concluída. Uma por vez.
#[derive(Default)]
struct FullScan(Mutex<FullScanState>);

#[derive(Default)]
struct FullScanState {
    running: bool,
    started_ms: f64,
    control: Arc<klyn_services::walk::Control>,
    progress: Arc<ScanProgress>,
    status: Arc<klyn_services::scan::ScanStatus>,
    report: Option<ScanReportDto>,
    /// Já tentou ler o relatório salvo da última abertura (só tenta uma vez por execução).
    disk_checked: bool,
}

/// Arquivo com o último relatório de varredura, para não perder uma varredura demorada ao fechar o app.
const LAST_SCAN_FILE: &str = "ultima-varredura.json";
/// Limite de leitura do arquivo salvo: um arquivo maior que isso é ignorado.
const LAST_SCAN_MAX_BYTES: u64 = 32 * 1024 * 1024;

fn last_scan_path(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|d| d.join(LAST_SCAN_FILE))
}

/// Grava o relatório sem deixar um arquivo pela metade (escreve ao lado e troca). Falhar aqui só
/// significa que o relatório não sobrevive ao fechamento do app; nada mais é afetado.
fn save_last_scan(app: &tauri::AppHandle, report: &ScanReportDto) {
    let Some(path) = last_scan_path(app) else {
        return;
    };
    let Ok(json) = serde_json::to_vec(report) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn load_last_scan(app: &tauri::AppHandle) -> Option<ScanReportDto> {
    let path = last_scan_path(app)?;
    if std::fs::metadata(&path).ok()?.len() > LAST_SCAN_MAX_BYTES {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn open_journal(app: &tauri::AppHandle) -> Result<Store, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Store::open(&dir.join("klyn.db")).map_err(|e| e.to_string())
}

/// Informa ao núcleo se a janela está visível, para reduzir a amostragem quando não está.
#[tauri::command]
#[specta::specta]
fn set_window_visible(visible: bool, state: State<'_, SamplingState>) {
    state.visible.store(visible, Ordering::Relaxed);
}

/// Fechar pelo X mantém o Klyn em segundo plano? (padrão: sim, no Windows)
#[tauri::command]
#[specta::specta]
fn get_close_to_tray(tray: State<'_, tray::TrayState>) -> bool {
    tray.is_enabled()
}

/// Liga ou desliga "fechar pelo X mantém em segundo plano".
#[tauri::command]
#[specta::specta]
fn set_close_to_tray(
    enabled: bool,
    tray: State<'_, tray::TrayState>,
    journal: State<'_, JournalState>,
) {
    tray.enabled.store(enabled, Ordering::Relaxed);
    tray::save_flag(&journal.0, tray::CLOSE_TO_TRAY_KEY, enabled);
}

/// Esconde a janela na bandeja (depois do aviso da primeira vez). `remember` marca o aviso como visto.
#[tauri::command]
#[specta::specta]
fn hide_to_tray(
    remember: bool,
    app: tauri::AppHandle,
    tray: State<'_, tray::TrayState>,
    journal: State<'_, JournalState>,
) {
    if remember {
        tray.notice_seen.store(true, Ordering::Relaxed);
        tray::save_flag(&journal.0, tray::NOTICE_SEEN_KEY, true);
    }
    #[cfg(any(windows, target_os = "linux"))]
    tray::hide_main(&app);
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = app;
}

/// Sai do Klyn de verdade (o menu do ícone e o aviso usam o mesmo caminho).
#[tauri::command]
#[specta::specta]
fn quit_app(app: tauri::AppHandle) {
    quit(&app);
}

/// Sai do Klyn de verdade. Desfaz o que o Klyn mexeu (Modo Foco, processos congelados) por até
/// 2 s, em outra thread, e sai mesmo que o diário esteja ocupado: sair nunca pode travar.
pub(crate) fn quit(app: &tauri::AppHandle) {
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = app.clone();
    std::thread::spawn(move || {
        focus::shutdown(&worker);
        procactions::shutdown(&worker);
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(Duration::from_secs(2));
    // Rede de segurança: se algo ainda segurar o encerramento normal, o processo cai em 5 s.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(5));
        std::process::exit(0);
    });
    app.exit(0);
}

/// Textos do menu do ícone na língua escolhida na interface.
#[tauri::command]
#[specta::specta]
fn set_tray_labels(open: String, quit: String, tip: String, app: tauri::AppHandle) {
    #[cfg(any(windows, target_os = "linux"))]
    tray::relabel(&app, &open, &quit, &tip);
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (open, quit, tip, app);
}

/// Transmite amostras de CPU pelo canal até a interface fechar o canal.
#[tauri::command]
#[specta::specta]
async fn stream_cpu(
    on_sample: Channel<CpuSample>,
    state: State<'_, SamplingState>,
) -> Result<(), String> {
    let metrics = platform::system_metrics().map_err(|e| e.to_string())?;
    let visible = state.visible.clone();

    loop {
        let interval = if visible.load(Ordering::Relaxed) {
            VISIBLE_INTERVAL
        } else {
            HIDDEN_INTERVAL
        };
        tokio::time::sleep(interval).await;

        let sample = match metrics.cpu_usage() {
            Ok(m) => CpuSample::from(m),
            Err(e) => CpuSample::failed(e.to_string()),
        };
        // Se a interface fechou o canal, encerra a transmissão.
        if on_sample.send(sample).is_err() {
            return Ok(());
        }
    }
}

/// A leitura de GPU espera 300 ms entre duas coletas; por isso roda a cada N amostras,
/// fora do laço principal, e o último valor lido é reaproveitado.
const GPU_EVERY: u32 = 5;

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

/// Retenção do histórico por minuto (aprovada: 30 dias).
const HISTORY_RETENTION_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// Minutos com menos amostras que isto não são gravados (com a janela oculta há ~12/min).
const MIN_SAMPLES_PER_MINUTE: u32 = 10;

fn sustained_finding(
    kind: &str,
    module: &str,
    s: klyn_core::findings::Sustained,
    now_ms: i64,
) -> FindingDto {
    FindingDto {
        kind: kind.into(),
        subject: None,
        value: s.current,
        threshold: HIGH_USAGE_PERCENT,
        sustained_seconds: u32::try_from(((now_ms - s.since_ms) / 1000).max(0)).ok(),
        module: module.into(),
    }
}

fn record_minute(journal: &JournalState, metric: &str, stat: &klyn_core::history::MinuteStat) {
    if stat.samples < MIN_SAMPLES_PER_MINUTE {
        return;
    }
    // try_lock: o laço de amostragem nunca espera pelo banco.
    if let Ok(guard) = journal.0.try_lock() {
        if let Ok(store) = guard.as_ref() {
            let _ = store.metrics_record(metric, stat);
        }
    }
}

/// De quanto em quanto tempo o uso de cada disco é guardado.
const DISK_RECORD_EVERY_MS: i64 = 30 * 60 * 1000;

fn disk_metric(mount: &str) -> String {
    format!("disk:{}", mount.to_lowercase())
}

fn record_disks(journal: &JournalState, volumes: &[VolumeDto], ts_ms: i64) {
    if let Ok(guard) = journal.0.try_lock() {
        if let Ok(store) = guard.as_ref() {
            for v in volumes {
                let used = (v.total_bytes - v.free_bytes).max(0.0);
                let stat = klyn_core::history::MinuteStat {
                    minute_start_ms: ts_ms - ts_ms.rem_euclid(60_000),
                    avg: used,
                    max: used,
                    p95: v.total_bytes,
                    samples: 1,
                };
                let _ = store.metrics_record(&disk_metric(&v.mount), &stat);
            }
        }
    }
}

/// Uso de um disco nos últimos 30 dias e quanto falta para encher, se a tendência for clara.
#[tauri::command]
#[specta::specta]
async fn disk_growth(
    mount: String,
    journal: State<'_, JournalState>,
) -> Result<dto::DiskGrowthDto, String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    let now = now_ms() as i64;
    let rows = store
        .metrics_range(&disk_metric(&mount), now - HISTORY_RETENTION_MS, now + 1)
        .map_err(|e| e.to_string())?;
    let points: Vec<klyn_core::growth::UsedPoint> = rows
        .iter()
        .map(|r| klyn_core::growth::UsedPoint {
            at_ms: r.minute_start_ms,
            used_bytes: r.avg,
        })
        .collect();
    let total = rows.last().map(|r| r.p95).filter(|t| *t > 0.0);
    Ok(dto::DiskGrowthDto {
        mount,
        bytes_per_day: klyn_core::growth::growth_per_day(&points),
        days_until_full: total.and_then(|t| klyn_core::growth::days_until_full(&points, t)),
        total_bytes: total,
        points: points
            .iter()
            .map(|p| dto::GrowthPointDto {
                at_ms: p.at_ms as f64,
                used_bytes: p.used_bytes,
            })
            .collect(),
    })
}

fn prune_history(journal: &JournalState) {
    let cutoff = now_ms() as i64 - HISTORY_RETENTION_MS;
    if let Ok(guard) = journal.0.lock() {
        if let Ok(store) = guard.as_ref() {
            let _ = store.metrics_prune(cutoff);
        }
    }
}

/// Transmite o pacote completo do Painel (CPU, memória, GPU, uptime, volumes).
#[tauri::command]
#[specta::specta]
async fn stream_snapshot(
    on_snapshot: Channel<Snapshot>,
    state: State<'_, SamplingState>,
    journal: State<'_, JournalState>,
) -> Result<(), String> {
    let metrics: Arc<dyn klyn_platform::SystemMetrics> =
        Arc::from(platform::system_metrics().map_err(|e| e.to_string())?);
    // Os volumes mudam devagar e a consulta pode demorar (pendrive, disco que acorda): ficam fora
    // da thread do runtime e são relidos a cada 5 amostras.
    let mut volumes_cache: Option<(Vec<VolumeDto>, Option<String>)> = None;
    let mut volumes_age: u32 = 0;
    let visible = state.visible.clone();
    let mut gpu: Option<GpuDto> = None;
    let mut tick: u32 = 0;
    let mut cpu_high = SustainedTracker::new(HIGH_USAGE_PERCENT, SUSTAINED_MS);
    let mut memory_high = SustainedTracker::new(HIGH_USAGE_PERCENT, SUSTAINED_MS);
    let mut cpu_minutes = MinuteAggregator::new();
    let mut memory_minutes = MinuteAggregator::new();
    prune_history(&journal);
    let mut last_disk_record_ms: i64 = 0;

    loop {
        let interval = if visible.load(Ordering::Relaxed) {
            VISIBLE_INTERVAL
        } else {
            HIDDEN_INTERVAL
        };
        tokio::time::sleep(interval).await;

        // Escondido, a GPU não é lida (é a leitura mais cara); fica o último valor, e a primeira
        // leitura sempre acontece.
        if gpu.is_none() || (tick.is_multiple_of(GPU_EVERY) && visible.load(Ordering::Relaxed)) {
            let read = tauri::async_runtime::spawn_blocking(|| platform::gpu_source().gpu_usage())
                .await
                .map_err(|e| e.to_string())?;
            gpu = Some(match read {
                Ok(g) => GpuDto::from(g),
                Err(e) => GpuDto {
                    utilization: Reading::unavailable(e.to_string()),
                    source: "-".into(),
                },
            });
        }
        tick = tick.wrapping_add(1);

        let cpu_read = {
            let m = metrics.clone();
            tauri::async_runtime::spawn_blocking(move || m.cpu_usage())
                .await
                .map_err(|e| e.to_string())?
        };
        let cpu = match cpu_read {
            Ok(m) => CpuSample::from(m),
            Err(e) => CpuSample::failed(e.to_string()),
        };
        let memory = match metrics.memory() {
            Ok(m) => MemoryDto::from_info(m),
            Err(e) => MemoryDto::unavailable(e.to_string()),
        };
        let uptime_seconds = match metrics.uptime() {
            Ok(u) => Reading::available(u.seconds as f64),
            Err(e) => Reading::unavailable(e.to_string()),
        };
        if volumes_cache.is_none() || volumes_age >= 5 {
            volumes_age = 0;
            let m = metrics.clone();
            let read = tauri::async_runtime::spawn_blocking(move || m.volumes())
                .await
                .map_err(|e| e.to_string())?;
            volumes_cache = Some(match read {
                Ok(v) => (v.into_iter().map(VolumeDto::from).collect(), None),
                Err(e) => (Vec::new(), Some(e.to_string())),
            });
        }
        volumes_age += 1;
        let (volumes, volumes_unavailable_reason) = volumes_cache.clone().unwrap_or_default();

        let ts = now_ms();
        let ts_i = ts as i64;
        let mut findings = Vec::new();
        if let Some(s) = cpu_high.observe(ts_i, cpu.value) {
            findings.push(sustained_finding("cpu_high", "performance", s, ts_i));
        }
        if let Some(s) = memory_high.observe(ts_i, memory.used_percent.value) {
            findings.push(sustained_finding("memory_high", "memory", s, ts_i));
        }
        for v in &volumes {
            if disk_almost_full(v.used_percent) {
                findings.push(FindingDto {
                    kind: "disk_full".into(),
                    subject: Some(v.mount.clone()),
                    value: v.used_percent,
                    threshold: HIGH_USAGE_PERCENT,
                    sustained_seconds: None,
                    module: "storage".into(),
                });
            }
        }
        // Uso dos discos a cada meia hora, para mostrar a tendência e projetar quando enche.
        if ts_i - last_disk_record_ms >= DISK_RECORD_EVERY_MS {
            last_disk_record_ms = ts_i;
            record_disks(&journal, &volumes, ts_i);
        }
        // Histórico por minuto: grava minutos com amostras suficientes sem nunca bloquear.
        if let Some(v) = cpu.value {
            if let Some(stat) = cpu_minutes.push(ts_i, v) {
                record_minute(&journal, "cpu", &stat);
            }
        }
        if let Some(v) = memory.used_percent.value {
            if let Some(stat) = memory_minutes.push(ts_i, v) {
                record_minute(&journal, "ram", &stat);
            }
        }

        let snapshot = Snapshot {
            timestamp_ms: ts,
            cpu,
            memory,
            gpu: gpu.clone(),
            uptime_seconds,
            volumes,
            volumes_unavailable_reason,
            findings,
        };
        if on_snapshot.send(snapshot).is_err() {
            return Ok(());
        }
    }
}

/// Lista os itens de inicialização (só leitura; nada é alterado).
#[tauri::command]
#[specta::specta]
async fn list_startup_items() -> Result<Vec<StartupItemDto>, String> {
    let mut items =
        tauri::async_runtime::spawn_blocking(|| platform::startup_registry().startup_items())
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
    items.sort_by_key(|a| a.name.to_lowercase());
    // Medição do que roda agora; se a lista de processos falhar, os itens ficam sem medição.
    let processes = tauri::async_runtime::spawn_blocking(|| platform::process_source().processes())
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();
    let mut impacts: std::collections::HashMap<String, StartupImpactDto> =
        klyn_services::startup_impact::measure(&items, &processes)
            .into_iter()
            .map(|i| (i.item_id.clone(), StartupImpactDto::from(i)))
            .collect();
    Ok(items
        .into_iter()
        .map(|i| {
            let impact = impacts.remove(&i.id);
            let mut dto = StartupItemDto::from(i);
            dto.impact = impact;
            dto
        })
        .collect())
}

/// Saúde dos discos como o Windows informa. Só leitura; campos que o disco não informa vêm vazios.
#[tauri::command]
#[specta::specta]
async fn get_disk_health() -> Result<Vec<DiskHealthDto>, String> {
    tauri::async_runtime::spawn_blocking(|| platform::disk_health_source().disk_health())
        .await
        .map_err(|e| e.to_string())?
        .map(|v| v.into_iter().map(DiskHealthDto::from).collect())
        .map_err(|e| e.to_string())
}

/// Lê a tabela SMART com permissão de administrador (Linux), só quando a pessoa pede.
#[tauri::command]
#[specta::specta]
async fn get_disk_health_privileged() -> Result<Vec<DiskHealthDto>, String> {
    tauri::async_runtime::spawn_blocking(|| platform::disk_health_source().disk_health_privileged())
        .await
        .map_err(|e| e.to_string())?
        .map(|v| v.into_iter().map(DiskHealthDto::from).collect())
        .map_err(|e| e.to_string())
}

/// Bateria: carga, desgaste e ciclos como o Windows informa. `None` em equipamento sem bateria.
#[tauri::command]
#[specta::specta]
async fn get_battery() -> Result<Option<BatteryDto>, String> {
    tauri::async_runtime::spawn_blocking(|| platform::battery_source().battery())
        .await
        .map_err(|e| e.to_string())?
        .map(|b| b.map(BatteryDto::from))
        .map_err(|e| e.to_string())
}

/// Eventos críticos e erros dos últimos 7 dias (Sistema e Aplicativo), agrupados. Só leitura.
#[tauri::command]
#[specta::specta]
async fn get_critical_events() -> Result<Vec<EventGroupDto>, String> {
    tauri::async_runtime::spawn_blocking(|| platform::event_log_source().critical_events())
        .await
        .map_err(|e| e.to_string())?
        .map(EventGroupDto::from_records)
        .map_err(|e| e.to_string())
}

/// Descrição do equipamento (CPU, GPU, memória, discos, placa, BIOS, sistema). Só leitura.
/// A consulta ao WMI é lenta na primeira vez, por isso roda fora da interface.
#[tauri::command]
#[specta::specta]
async fn get_hardware() -> Result<HardwareDto, String> {
    tauri::async_runtime::spawn_blocking(|| platform::hardware_source().hardware())
        .await
        .map_err(|e| e.to_string())?
        .map(HardwareDto::from)
        .map_err(|e| e.to_string())
}

/// Pede ao Windows um ponto de restauração (administrador, UAC). Só é chamado depois que o
/// usuário aceita; sem diário aberto, nada é feito. O Windows limita a um ponto por 24 h.
#[tauri::command]
#[specta::specta]
async fn create_restore_point(
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
) -> Result<EndOutcomeDto, String> {
    {
        let guard = journal
            .0
            .lock()
            .map_err(|_| "diário indisponível".to_owned())?;
        if let Err(e) = guard.as_ref() {
            return Err(format!("diário indisponível; nada foi criado ({e})"));
        }
    }
    let plan = klyn_services::restore_point::plan_create(
        &plans.0,
        "Klyn: antes de alterar serviços do Windows",
    )
    .map_err(|e| e.to_string())?;
    let (approved, result) = tauri::async_runtime::spawn_blocking(move || {
        let elevation = platform::elevation();
        klyn_services::restore_point::run_elevated(plan, &platform::policy(), elevation.as_ref())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    let status = result
        .items()
        .first()
        .map(|o| o.status.clone())
        .ok_or("resultado vazio")?;
    let journaled = match journal.0.lock() {
        Ok(mut guard) => guard.as_mut().is_ok_and(|store| {
            store
                .journal_record(&approved, &result, now_ms() as i64)
                .is_ok()
        }),
        Err(_) => false,
    };
    Ok(EndOutcomeDto::new(&status, journaled))
}

/// Pergunta à política o que ela diz sobre desinstalar este app. Não altera nada.
#[tauri::command]
#[specta::specta]
async fn review_uninstall_app(app_id: String) -> Result<UninstallReviewDto, String> {
    let apps = tauri::async_runtime::spawn_blocking(|| platform::app_inventory().installed_apps())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let (name, verdict) = klyn_services::uninstall::review(&apps, &app_id, &platform::policy())
        .map_err(|e| e.to_string())?;
    Ok(UninstallReviewDto::new(app_id, name, verdict))
}

/// Desinstala um app: plano, aprovação pela política (confirmação reforçada obrigatória),
/// desinstalador do próprio programa e diário. O Klyn não apaga arquivos do programa.
#[tauri::command]
#[specta::specta]
async fn uninstall_app(
    app_id: String,
    strongly_confirmed: bool,
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
) -> Result<EndOutcomeDto, String> {
    // Sem diário não há ação: confere antes, sem segurar o bloqueio durante a desinstalação.
    {
        let guard = journal
            .0
            .lock()
            .map_err(|_| "diário indisponível".to_owned())?;
        if let Err(e) = guard.as_ref() {
            return Err(format!("diário indisponível; nada foi desinstalado ({e})"));
        }
    }
    let apps = tauri::async_runtime::spawn_blocking(|| platform::app_inventory().installed_apps())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let plan = klyn_services::uninstall::plan_uninstall(&plans.0, &apps, &app_id)
        .map_err(|e| e.to_string())?;
    // O desinstalador do programa pode demorar (janela própria): roda fora da interface.
    let (approved, result) = tauri::async_runtime::spawn_blocking(move || {
        let policy = platform::policy();
        klyn_services::uninstall::run_uninstall(plan, &policy, strongly_confirmed, &|id, name| {
            platform::uninstall_app(id, name, &policy)
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    let status = result
        .items()
        .first()
        .map(|o| o.status.clone())
        .ok_or("resultado vazio")?;
    let journaled = match journal.0.lock() {
        Ok(mut guard) => guard.as_mut().is_ok_and(|store| {
            store
                .journal_record(&approved, &result, now_ms() as i64)
                .is_ok()
        }),
        Err(_) => false,
    };
    Ok(EndOutcomeDto::new(&status, journaled))
}

/// Ativa ou desativa um item de inicialização do usuário. Sem diário aberto, nada é feito.
#[tauri::command]
#[specta::specta]
async fn set_startup_item_enabled(
    item_id: String,
    enabled: bool,
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
) -> Result<CleanupItemResultDto, String> {
    // Uma alteração elevada por vez, mas sem segurar o diário: o UAC pode ficar aberto por
    // minutos e o encerramento do app precisa do diário para sair.
    let _one_at_a_time = ELEVATED_OPS.lock().unwrap_or_else(|p| p.into_inner());
    ensure_journal_open(&journal)?;
    let current = platform::startup_registry()
        .startup_items()
        .map_err(|e| e.to_string())?;
    let plan = klyn_services::startup::plan_set_enabled(&plans.0, &current, &item_id, enabled)
        .map_err(|e| e.to_string())?;
    let source = current
        .iter()
        .find(|i| i.id == item_id)
        .map(|i| i.source)
        .ok_or_else(|| "item não encontrado".to_owned())?;
    let (approved, result) = if klyn_services::startup::needs_admin(source) {
        // Itens de todos os usuários: só o auxiliar elevado (UAC) escreve em HKLM.
        let elevation = platform::elevation();
        klyn_services::startup::run_elevated(plan, &platform::policy(), &[], elevation.as_ref())
            .map_err(|e| e.to_string())?
    } else {
        let first = klyn_services::startup::run_set_enabled(
            plan,
            &platform::policy(),
            &platform::set_startup_enabled,
        )
        .map_err(|e| e.to_string())?;
        let denied = matches!(
            first.1.items().first().map(|o| &o.status),
            Some(klyn_core::plan::ItemStatus::Failed {
                kind: klyn_core::plan::FailureKind::AccessDenied,
                ..
            })
        );
        if denied && source == klyn_platform::model::StartupSource::ScheduledTask {
            // O Windows negou sem administrador: pede elevação (UAC) com um plano novo.
            let again =
                klyn_services::startup::plan_set_enabled(&plans.0, &current, &item_id, enabled)
                    .map_err(|e| e.to_string())?;
            let elevation = platform::elevation();
            klyn_services::startup::run_elevated(
                again,
                &platform::policy(),
                &[],
                elevation.as_ref(),
            )
            .map_err(|e| e.to_string())?
        } else {
            first
        }
    };
    let journaled = record_in_journal(&journal, &approved, &result);
    let (status, detail) = match result.items().first().map(|o| &o.status) {
        Some(klyn_core::plan::ItemStatus::Succeeded) => ("done", None),
        Some(klyn_core::plan::ItemStatus::Skipped) => ("skipped", None),
        Some(klyn_core::plan::ItemStatus::Failed { detail, .. }) => ("failed", detail.clone()),
        None => ("failed", Some("resultado vazio".to_owned())),
    };
    let detail = if journaled {
        detail
    } else {
        Some(detail.unwrap_or_default() + " (não foi possível gravar no diário)")
    };
    Ok(CleanupItemResultDto {
        path: item_id,
        status: status.to_owned(),
        detail,
    })
}

/// Lista os aplicativos instalados (Win32 e MSIX), só leitura.
#[tauri::command]
#[specta::specta]
async fn list_installed_apps() -> Result<Vec<InstalledAppDto>, String> {
    let apps = tauri::async_runtime::spawn_blocking(|| platform::app_inventory().installed_apps())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(apps.into_iter().map(InstalledAppDto::from).collect())
}

/// Lista os serviços do sistema com o veredito da política para desativá-los e o estado salvo.
#[tauri::command]
#[specta::specta]
async fn list_services(journal: State<'_, JournalState>) -> Result<Vec<ServiceDto>, String> {
    let list = tauri::async_runtime::spawn_blocking(|| platform::service_control().services())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let saved = match journal.0.lock() {
        Ok(g) => g
            .as_ref()
            .ok()
            .and_then(|s| s.service_prev_list().ok())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    let policy = platform::policy();
    let mut out: Vec<ServiceDto> = list
        .into_iter()
        .map(|s| {
            let verdict = policy.check(&klyn_core::plan::Operation::SetServiceStartMode {
                name: s.name.clone(),
                mode: klyn_core::plan::ServiceStartMode::Disabled,
            });
            let prev = saved
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(&s.name))
                .map(|p| p.previous_mode.clone());
            ServiceDto::new(s, verdict, prev)
        })
        .collect();
    out.sort_by_key(|s| s.display_name.to_lowercase());
    Ok(out)
}

/// Muda o tipo de início de um serviço (pede administrador/UAC). Guarda o estado anterior antes
/// de mexer; sem diário aberto, nada é feito.
#[tauri::command]
#[specta::specta]
async fn set_service_start_mode(
    name: String,
    mode: String,
    strongly_confirmed: bool,
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
) -> Result<EndOutcomeDto, String> {
    let target = dto::parse_mode(&mode).ok_or_else(|| "modo inválido".to_owned())?;
    change_service(&name, target, strongly_confirmed, false, &plans, &journal)
}

/// Devolve o serviço ao tipo de início que ele tinha antes de o Klyn mexer.
#[tauri::command]
#[specta::specta]
async fn restore_service_start_mode(
    name: String,
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
) -> Result<EndOutcomeDto, String> {
    let prev = {
        let guard = journal
            .0
            .lock()
            .map_err(|_| "diário indisponível".to_owned())?;
        let store = guard
            .as_ref()
            .map_err(|e| format!("diário indisponível ({e})"))?;
        store
            .service_prev_get(&name)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "o Klyn não guardou o estado anterior deste serviço".to_owned())?
    };
    let target = dto::parse_mode(&prev.previous_mode).ok_or("estado salvo inválido")?;
    // Voltar ao estado original nunca é mais arriscado que o que o usuário já tinha: sem
    // confirmação reforçada extra, mas a política continua barrando os protegidos.
    change_service(&name, target, true, true, &plans, &journal)
}

fn change_service(
    name: &str,
    target: klyn_core::plan::ServiceStartMode,
    strongly_confirmed: bool,
    restoring: bool,
    plans: &Plans,
    journal: &JournalState,
) -> Result<EndOutcomeDto, String> {
    let _one_at_a_time = ELEVATED_OPS.lock().unwrap_or_else(|p| p.into_inner());
    ensure_journal_open(journal)?;

    let control = platform::service_control();
    let current = control
        .services()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| "serviço não encontrado".to_owned())?;
    let before = match current.start_mode {
        klyn_platform::model::Access::Available(m) => m,
        _ => return Err("o tipo de início atual não pôde ser lido; nada foi alterado".to_owned()),
    };
    if before == target {
        return Err("o serviço já está nesse tipo de início".to_owned());
    }

    let plan = klyn_services::ServiceService::new(control.as_ref(), &plans.0)
        .plan_set_start_mode(name, target)
        .map_err(|e| e.to_string())?;
    let confirmed: &[u32] = if strongly_confirmed { &[1] } else { &[] };
    let elevation = platform::elevation();
    let (approved, result) = klyn_services::startup::run_elevated(
        plan,
        &platform::policy(),
        confirmed,
        elevation.as_ref(),
    )
    .map_err(|e| e.to_string())?;

    let now = now_ms() as i64;
    let journaled = record_in_journal(journal, &approved, &result);
    let status = result
        .items()
        .first()
        .map(|o| o.status.clone())
        .ok_or("resultado vazio")?;
    if status == klyn_core::plan::ItemStatus::Succeeded {
        if let Ok(guard) = journal.0.lock() {
            if let Ok(store) = guard.as_ref() {
                if restoring {
                    let _ = store.service_prev_clear(name);
                } else {
                    // O estado de antes só é guardado depois do sucesso, mas vem da leitura de antes.
                    let _ = store.service_prev_save(name, dto::mode_code(before), now);
                }
            }
        }
    }
    Ok(EndOutcomeDto::new(&status, journaled))
}

/// Lista os processos agora. A coleta roda fora da thread de interface.
#[tauri::command]
#[specta::specta]
async fn list_processes(
    cpu: State<'_, ProcessCpu>,
    acts: State<'_, procactions::ProcActions>,
) -> Result<Vec<ProcessDto>, String> {
    let list = tauri::async_runtime::spawn_blocking(|| platform::process_source().processes())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    let mut guard = cpu.0.lock().unwrap_or_else(|p| p.into_inner());
    let ProcessCpuState {
        tracker,
        diagnostics,
        growth,
    } = &mut *guard;
    let mut dtos: Vec<ProcessDto> = list.into_iter().map(ProcessDto::from).collect();
    let policy = platform::policy();
    for p in &mut dtos {
        p.protected = policy.is_protected_process(p.pid, &p.name, p.path.as_deref());
        if let Some(t) = p.cpu_time_100ns {
            p.cpu_percent = tracker.observe(p.pid, now_ms, t, cores);
        }
        if let Some(g) = growth.observe(p.pid, now_ms as i64, p.private_bytes.map(|b| b as u64)) {
            p.growth_bytes_per_minute = Some(g.bytes_per_minute);
            p.growth_observed_minutes = Some(g.observed_minutes);
        } else if let Some(pr) = growth.progress(p.pid) {
            p.growth_collecting_minutes = Some(pr.span_minutes);
            p.growth_delta_bytes = Some(pr.delta_bytes);
        }
        p.high_cpu_seconds = diagnostics
            .observe(p.pid, now_ms as i64, p.cpu_percent)
            .map(|s| ((now_ms as i64 - s.since_ms) / 1000) as u32);
    }
    acts.mark(&mut dtos);
    let alive: Vec<u32> = dtos.iter().map(|p| p.pid).collect();
    tracker.retain_alive(&alive);
    diagnostics.retain_alive(&alive);
    growth.retain_alive(&alive);
    Ok(dtos)
}

/// Pergunta à política o que ela diz sobre encerrar este processo. Não altera nada.
#[tauri::command]
#[specta::specta]
async fn review_end_process(pid: u32, plans: State<'_, Plans>) -> Result<EndReviewDto, String> {
    let source = platform::process_source();
    let service = ProcessService::new(source.as_ref(), &plans.0);
    let (name, verdict) = service
        .review_end_process(pid, &platform::policy())
        .map_err(|e| e.to_string())?;
    Ok(EndReviewDto::new(pid, name, verdict))
}

/// Encerra um processo: plano, aprovação pela política, execução com revalidação e diário.
/// `strongly_confirmed` só vale se a interface mostrou a confirmação reforçada ao usuário.
#[tauri::command]
#[specta::specta]
async fn end_process(
    pid: u32,
    strongly_confirmed: bool,
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
) -> Result<EndOutcomeDto, String> {
    end_process_inner(pid, strongly_confirmed, &plans, &journal)
}

fn end_process_inner(
    pid: u32,
    strongly_confirmed: bool,
    plans: &Plans,
    journal: &JournalState,
) -> Result<EndOutcomeDto, String> {
    // Sem diário não há ação: o usuário não fica com uma alteração sem registro.
    let mut guard = journal
        .0
        .lock()
        .map_err(|_| "diário indisponível".to_owned())?;
    let store = guard
        .as_mut()
        .map_err(|e| format!("diário indisponível; nada foi encerrado ({e})"))?;

    let source = platform::process_source();
    let service = ProcessService::new(source.as_ref(), &plans.0);
    let policy = platform::policy();
    let (approved, result) = service
        .end_process(pid, &policy, strongly_confirmed, &|item| {
            platform::execute_end_process(item, &policy)
        })
        .map_err(|e| e.to_string())?;

    let journaled = store
        .journal_record(&approved, &result, now_ms() as i64)
        .is_ok();
    let status = result
        .items()
        .first()
        .map(|o| o.status.clone())
        .ok_or("resultado vazio")?;
    Ok(EndOutcomeDto::new(&status, journaled))
}

/// Temperaturas de CPU e GPU de todas as fontes disponíveis. Somente leitura; a varredura leva
/// algumas centenas de milissegundos (WMI), por isso roda fora da interface.
#[tauri::command]
#[specta::specta]
async fn temperatures() -> Result<TemperatureDto, String> {
    let Some(source) = platform::temperature_source() else {
        return Err("a leitura de temperatura só existe no Windows por enquanto".into());
    };
    let scan = tauri::async_runtime::spawn_blocking(move || source.scan())
        .await
        .map_err(|e| e.to_string())?;
    Ok(TemperatureDto::new(klyn_core::temperature::summarize(scan)))
}

/// Abre a página OFICIAL de um programa de sensores no navegador. Só endereços fixos
/// (HWiNFO, LibreHardwareMonitor, MSI Afterburner, Core Temp, GPU-Z, HWMonitor); o Klyn não baixa nem instala nada.
#[tauri::command]
#[specta::specta]
fn open_sensor_page(tool: String) -> Result<(), String> {
    let url = match tool.as_str() {
        "hwinfo" => "https://www.hwinfo.com/download/",
        "msiAfterburner" => "https://www.msi.com/Landing/afterburner/graphics-cards",
        "coreTemp" => "https://www.alcpu.com/CoreTemp/",
        "gpuZ" => "https://www.techpowerup.com/gpuz/",
        "hwMonitor" => "https://www.cpuid.com/softwares/hwmonitor.html",
        "libreHardwareMonitor" => {
            "https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases"
        }
        _ => return Err("programa desconhecido".into()),
    };
    #[cfg(windows)]
    {
        klyn_platform_windows::open_https_page(url)
    }
    #[cfg(target_os = "linux")]
    {
        klyn_platform_linux::session::open_https_page(url)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = url;
        Err("abrir páginas não está disponível neste sistema".into())
    }
}

/// Abre no Explorer a pasta onde um item estava (só a pasta, nunca o item). Usado pelo pop-up
/// de restauração da Atividade recente.
#[tauri::command]
#[specta::specta]
fn open_item_folder(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        klyn_platform_windows::open_folder_of(&path)
    }
    #[cfg(target_os = "linux")]
    {
        klyn_platform_linux::session::open_folder_of(&path)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = path;
        Err("abrir pastas não está disponível neste sistema".into())
    }
}

/// Move arquivos escolhidos para outra pasta ou outro disco. Cada arquivo é copiado, relido e
/// comparado (tamanho e SHA-256) antes de o original ser removido; se algo falhar, o original
/// fica onde estava. Origem e destino passam pela política de caminhos protegidos.
#[tauri::command]
#[specta::specta]
async fn move_files_verified(
    paths: Vec<String>,
    dest_dir: String,
) -> Result<dto::MoveFilesDto, String> {
    use klyn_core::policy::Verdict;
    use klyn_services::relocate::{move_verified, MoveStatus};
    let policy = platform::policy();
    let dest = dest_dir.trim().to_string();
    if dest.is_empty() {
        return Err("escolha a pasta de destino".into());
    }
    if let Verdict::Deny(reason) = policy.check_path(&dest) {
        return Err(format!("destino não permitido: {reason:?}"));
    }
    let mut items: Vec<dto::MoveItemDto> = Vec::new();
    let mut allowed: Vec<String> = Vec::new();
    for p in paths {
        match policy.check_path(&p) {
            Verdict::Deny(reason) => items.push(dto::MoveItemDto {
                path: p,
                status: "failed".into(),
                bytes: 0.0,
                dest: None,
                detail: Some(format!("protegido: {reason:?}")),
            }),
            _ => allowed.push(p),
        }
    }
    let moved = tauri::async_runtime::spawn_blocking(move || {
        move_verified(&allowed, std::path::Path::new(&dest))
    })
    .await
    .map_err(|e| e.to_string())?;
    items.extend(moved.into_iter().map(|o| {
        dto::MoveItemDto {
            path: o.path,
            status: match o.status {
                MoveStatus::Moved => "moved",
                MoveStatus::CopiedOriginalKept => "copiedOriginalKept",
                MoveStatus::Failed => "failed",
            }
            .into(),
            bytes: o.bytes as f64,
            dest: o.dest,
            detail: o.detail,
        }
    }));
    Ok(dto::MoveFilesDto { items })
}

/// Programas em segundo plano, sem janela, que o Klyn sugere encerrar para liberar memória.
/// Só leitura: a lista nasce de uma regra fechada (`klyn-core::relief`) e nada é encerrado aqui.
fn relief_now() -> Result<Vec<klyn_core::relief::Candidate>, String> {
    let list = platform::process_source()
        .processes()
        .map_err(|e| e.to_string())?;
    let windowed = platform::visible_window_pids()?;
    let procs: Vec<klyn_core::relief::ProcView> = list
        .into_iter()
        .map(|p| {
            let dto = ProcessDto::from(p);
            klyn_core::relief::ProcView {
                pid: dto.pid,
                name: dto.name,
                path: dto.path,
                private_bytes: dto.private_bytes.map(|b| b as u64),
            }
        })
        .collect();
    Ok(klyn_core::relief::suggest(
        &procs,
        &windowed,
        &platform::policy(),
    ))
}

#[tauri::command]
#[specta::specta]
async fn memory_relief_candidates() -> Result<Vec<ReliefCandidateDto>, String> {
    let list = tauri::async_runtime::spawn_blocking(relief_now)
        .await
        .map_err(|e| e.to_string())??;
    Ok(list
        .into_iter()
        .map(|c| ReliefCandidateDto {
            pid: c.pid,
            name: c.name,
            path: c.path,
            private_bytes: c.private_bytes.unwrap_or(0) as f64,
            reason: c.reason.code().to_owned(),
        })
        .collect())
}

fn available_memory_bytes() -> Option<u64> {
    platform::memory_detail_source()
        .memory_detail()
        .ok()
        .map(|d| d.available_bytes)
}

/// Encerra os programas marcados. A lista é refeita agora: só encerra o que continua sendo candidato
/// (sem janela aberta, mesmo programa). Mede a memória disponível antes e depois; sem número inventado.
#[tauri::command]
#[specta::specta]
async fn memory_relief_apply(
    pids: Vec<u32>,
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
) -> Result<ReliefResultDto, String> {
    let current = tauri::async_runtime::spawn_blocking(relief_now)
        .await
        .map_err(|e| e.to_string())??;
    let before = available_memory_bytes();
    let known_pids: std::collections::HashSet<u32> = current.iter().map(|c| c.pid).collect();
    let mut items = Vec::new();
    for pid in pids {
        let Some(c) = current.iter().find(|c| c.pid == pid) else {
            items.push(ReliefItemDto {
                pid,
                name: String::new(),
                status: "skipped".into(),
                failure: Some("TargetChanged".into()),
                detail: Some(
                    "o programa mudou desde que a lista foi feita; nada foi encerrado".into(),
                ),
            });
            continue;
        };
        // Um erro em um programa não pode esconder o resultado dos outros.
        match end_process_inner(pid, false, &plans, &journal) {
            Ok(outcome) => items.push(ReliefItemDto {
                pid,
                name: c.name.clone(),
                status: outcome.status,
                failure: outcome.failure,
                detail: outcome.detail,
            }),
            Err(e) => items.push(ReliefItemDto {
                pid,
                name: c.name.clone(),
                status: "failed".into(),
                failure: Some("Other".into()),
                detail: Some(e),
            }),
        }
    }
    // O Windows leva um instante para devolver a memória (e para o programa, se ele se reabrir).
    tokio::time::sleep(Duration::from_millis(1500)).await;
    // Não basta o Windows dizer "encerrado": confere se o processo sumiu e se o programa voltou.
    if let Ok(now) = platform::process_source().processes() {
        for it in items.iter_mut().filter(|i| i.status == "succeeded") {
            let still = now.iter().any(|p| p.pid == it.pid);
            let came_back = now.iter().any(|p| {
                p.image_name.eq_ignore_ascii_case(&it.name) && !known_pids.contains(&p.pid)
            });
            if still {
                it.status = "failed".into();
                it.failure = Some("StillRunning".into());
                it.detail =
                    Some("o Windows aceitou o encerramento, mas o processo continua aberto".into());
            } else if came_back {
                it.status = "reopened".into();
                it.detail = Some("encerrado, mas o programa abriu de novo sozinho".into());
            }
        }
    }
    let freed = match (before, available_memory_bytes()) {
        (Some(b), Some(a)) => Some(a as f64 - b as f64),
        _ => None,
    };
    Ok(ReliefResultDto {
        items,
        freed_bytes: freed,
    })
}

/// Memória em detalhe (standby, comprimida, commit, paginação) e a avaliação de pressão.
/// A coleta leva ~0,3 s (a paginação precisa de duas leituras), por isso roda fora da interface.
#[tauri::command]
#[specta::specta]
async fn memory_detail() -> Result<MemoryDetailDto, String> {
    let detail =
        tauri::async_runtime::spawn_blocking(|| platform::memory_detail_source().memory_detail())
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
    let assessment = klyn_core::memory::assess(&klyn_core::memory::MemoryInputs {
        physical_total: detail.physical_total_bytes,
        available: detail.available_bytes,
        commit_total: detail.commit_total_bytes,
        commit_limit: detail.commit_limit_bytes,
        pages_input_per_sec: match &detail.pages_input_per_sec {
            klyn_platform::model::Access::Available(v) => Some(*v),
            _ => None,
        },
    });
    let mut dto = MemoryDetailDto::new(detail, assessment);
    dto.pages_input_peak = note_paging_peak(dto.pages_input_per_sec.value);
    Ok(dto)
}

/// Maior taxa de paginação vista nesta execução (bits de um f64 não negativo mais 1, que ordenam como inteiros; 0 = nenhuma leitura).
static PAGING_PEAK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Guarda a leitura se for a maior até agora e devolve o pico (`None` enquanto nunca houve leitura).
fn note_paging_peak(current: Option<f64>) -> Option<f64> {
    use std::sync::atomic::Ordering::Relaxed;
    if let Some(v) = current.filter(|v| v.is_finite() && *v >= 0.0) {
        PAGING_PEAK.fetch_max(v.to_bits() + 1, Relaxed);
    }
    match PAGING_PEAK.load(Relaxed) {
        0 => None,
        bits => Some(f64::from_bits(bits - 1)),
    }
}

/// Últimas ações registradas no diário. Sem diário, a lista vem vazia com o motivo no erro.
#[tauri::command]
#[specta::specta]
async fn recent_activity(
    limit: u32,
    journal: State<'_, JournalState>,
) -> Result<Vec<ActivityDto>, String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "diário indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("diário indisponível ({e})"))?;
    store
        .journal_recent(limit.min(50))
        .map(|rows| rows.into_iter().map(ActivityDto::from).collect())
        .map_err(|e| e.to_string())
}

/// Volumes montados, para escolher o que analisar.
#[tauri::command]
#[specta::specta]
async fn list_volumes() -> Result<Vec<VolumeDto>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        platform::system_metrics()
            .and_then(|m| m.volumes())
            .map(|v| v.into_iter().map(VolumeDto::from).collect())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Inicia a análise de espaço de uma pasta (somente leitura). Uma análise por vez.
#[tauri::command]
#[specta::specta]
async fn start_storage_scan(root: String, scan: State<'_, StorageScan>) -> Result<(), String> {
    klyn_core::path::NormalizedPath::parse(&root).map_err(|e| format!("caminho inválido: {e}"))?;
    let (cancel, progress) = {
        let mut st = scan
            .0
            .lock()
            .map_err(|_| "estado indisponível".to_owned())?;
        if st.running {
            return Err("já existe uma análise em andamento".to_owned());
        }
        st.running = true;
        st.root = Some(root.clone());
        st.report = None;
        st.cancel = Arc::new(AtomicBool::new(false));
        st.progress = Arc::new(ScanProgress::default());
        (st.cancel.clone(), st.progress.clone())
    };
    let app_root = root.clone();
    let handle = tauri::async_runtime::spawn_blocking(move || {
        let scanner = platform::file_scanner();
        scan_usage(scanner.as_ref(), &app_root, &cancel, &progress)
    });
    let report = handle.await.map_err(|e| e.to_string());
    let mut st = scan
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    st.running = false;
    st.report = report.ok().map(|r| UsageReportDto {
        root: r.root.into(),
        cancelled: r.cancelled,
        skipped_links: r.skipped_links as f64,
        unreadable_dirs: r.unreadable_dirs as f64,
    });
    Ok(())
}

/// Progresso da análise e, quando termina, o relatório.
#[tauri::command]
#[specta::specta]
fn storage_status(scan: State<'_, StorageScan>) -> Result<StorageStatusDto, String> {
    let st = scan
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    Ok(StorageStatusDto {
        running: st.running,
        root: st.root.clone(),
        files_seen: st.progress.files.load(Ordering::Relaxed) as f64,
        bytes_seen: st.progress.bytes.load(Ordering::Relaxed) as f64,
        report: st.report.clone(),
    })
}

/// Pede o cancelamento da análise em andamento; o resultado parcial fica disponível.
#[tauri::command]
#[specta::specta]
fn cancel_storage_scan(scan: State<'_, StorageScan>) -> Result<(), String> {
    let st = scan
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    st.cancel.store(true, Ordering::Relaxed);
    Ok(())
}

/// Pesquisa arquivos por nome, tipo, tamanho e idade (somente leitura). Uma por vez.
#[tauri::command]
#[specta::specta]
async fn start_file_search(
    query: SearchQueryDto,
    search: State<'_, FileSearch>,
) -> Result<(), String> {
    for r in &query.roots {
        klyn_core::path::NormalizedPath::parse(r).map_err(|e| format!("caminho inválido: {e}"))?;
    }
    if query.roots.is_empty() {
        return Err("escolha onde procurar".to_owned());
    }
    let (control, progress) = {
        let mut st = search
            .0
            .lock()
            .map_err(|_| "estado indisponível".to_owned())?;
        if st.running {
            return Err("já existe uma pesquisa em andamento".to_owned());
        }
        st.running = true;
        st.result = None;
        st.control = Arc::new(klyn_services::walk::Control::default());
        st.progress = Arc::new(ScanProgress::default());
        (st.control.clone(), st.progress.clone())
    };
    let now = now_ms();
    let q = klyn_services::search::SearchQuery {
        roots: query.roots,
        name: query.name,
        kinds: query
            .kinds
            .iter()
            .filter_map(|k| klyn_services::search::FileKind::from_code(k))
            .collect(),
        min_size: query.min_size_bytes.max(0.0) as u64,
        modified_before_ms: query
            .older_than_days
            .map(|d| (now - d.max(0.0) * 86_400_000.0).max(0.0) as u64),
    };
    let handle = tauri::async_runtime::spawn_blocking(move || {
        let scanner = platform::file_scanner();
        klyn_services::search::search(scanner.as_ref(), &q, &control, &progress)
    });
    let outcome = handle.await.map_err(|e| e.to_string());
    let policy = platform::policy();
    let mut st = search
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    st.running = false;
    st.result = outcome.ok().map(|o| SearchResultDto {
        hits: o
            .hits
            .into_iter()
            .map(|h| FileHitDto {
                blocked: dto::blocked_reason(&policy, &h.path),
                path: h.path,
                size_bytes: h.size_bytes as f64,
                modified_ms: h.modified_ms.map(|m| m as f64),
                kind: h.kind.code().to_owned(),
            })
            .collect(),
        truncated: o.truncated,
        matched: o.matched as f64,
        unreadable_dirs: o.unreadable_dirs as f64,
        cancelled: o.cancelled,
    });
    Ok(())
}

#[tauri::command]
#[specta::specta]
fn file_search_status(search: State<'_, FileSearch>) -> Result<SearchStatusDto, String> {
    let st = search
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    Ok(SearchStatusDto {
        running: st.running,
        files_seen: st.progress.files.load(Ordering::Relaxed) as f64,
        result: st.result.clone(),
    })
}

#[tauri::command]
#[specta::specta]
fn cancel_file_search(search: State<'_, FileSearch>) -> Result<(), String> {
    let st = search
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    st.control.cancel.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(windows)]
fn task_installed() -> bool {
    klyn_platform_windows::schedule::exists()
}
#[cfg(target_os = "linux")]
fn task_installed() -> bool {
    klyn_platform_linux::session::schedule_exists()
}
#[cfg(not(any(windows, target_os = "linux")))]
fn task_installed() -> bool {
    false
}

#[cfg(windows)]
fn install_task(cfg: &klyn_core::autoclean::AutoCleanConfig) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy();
    // Com "sempre como administrador" ligado, a tarefa pediria um UAC que ninguém vê.
    let bypass = klyn_platform_windows::run_as_admin_enabled(&exe);
    let xml = klyn_core::autoclean::task_xml(&exe, cfg.every, cfg.hour, bypass);
    klyn_platform_windows::schedule::install(&xml)
}
#[cfg(target_os = "linux")]
fn install_task(cfg: &klyn_core::autoclean::AutoCleanConfig) -> Result<(), String> {
    // No AppImage o executável real fica numa montagem temporária; o arquivo é o que vale.
    let exe = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .map_or_else(std::env::current_exe, Ok)
        .map_err(|e| e.to_string())?;
    klyn_platform_linux::session::schedule_install(&exe.to_string_lossy(), cfg.every, cfg.hour)
}
#[cfg(not(any(windows, target_os = "linux")))]
fn install_task(_: &klyn_core::autoclean::AutoCleanConfig) -> Result<(), String> {
    Err("o agendamento não existe neste sistema".to_owned())
}

#[cfg(windows)]
fn remove_task() -> Result<(), String> {
    klyn_platform_windows::schedule::remove()
}
#[cfg(target_os = "linux")]
fn remove_task() -> Result<(), String> {
    klyn_platform_linux::session::schedule_remove()
}
#[cfg(not(any(windows, target_os = "linux")))]
fn remove_task() -> Result<(), String> {
    Ok(())
}

fn auto_clean_dto(store: &Store) -> AutoCleanDto {
    use klyn_core::autoclean::{ALLOWED_CATEGORIES, MIN_AGE_CHOICES};
    let cfg = auto_clean::load_config(store);
    AutoCleanDto {
        enabled: cfg.enabled,
        every: cfg.every.code().to_owned(),
        hour: f64::from(cfg.hour),
        min_age_days: f64::from(cfg.min_age_days),
        categories: cfg.categories.clone(),
        allowed_categories: ALLOWED_CATEGORIES.iter().map(|c| (*c).to_owned()).collect(),
        age_choices: MIN_AGE_CHOICES.iter().map(|d| f64::from(*d)).collect(),
        custom: cfg.custom,
        ages: cfg
            .ages
            .iter()
            .map(|(c, d)| crate::dto::AutoCleanAgeDto {
                category: c.clone(),
                days: f64::from(*d),
            })
            .collect(),
        task_installed: task_installed(),
        supported: cfg!(any(windows, target_os = "linux")),
        last: auto_clean::load_last(store).map(Into::into),
    }
}

#[tauri::command]
#[specta::specta]
async fn auto_clean_get(journal: State<'_, JournalState>) -> Result<AutoCleanDto, String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    Ok(auto_clean_dto(store))
}

/// Salva a programação. Ligar cria a tarefa no Agendador; se ele recusar, nada fica ligado.
#[tauri::command]
#[specta::specta]
async fn auto_clean_set(
    input: AutoCleanInputDto,
    journal: State<'_, JournalState>,
) -> Result<AutoCleanDto, String> {
    let mut cfg = klyn_core::autoclean::AutoCleanConfig {
        enabled: input.enabled,
        every: klyn_core::autoclean::Every::from_code(&input.every)
            .ok_or("periodicidade desconhecida")?,
        hour: input.hour.clamp(0.0, 23.0) as u8,
        min_age_days: input.min_age_days.max(0.0) as u32,
        categories: input.categories,
        custom: input.custom,
        ages: input
            .ages
            .into_iter()
            .map(|a| (a.category, a.days.max(0.0) as u32))
            .collect(),
    }
    .sanitized();
    if cfg.enabled && cfg.categories.is_empty() {
        return Err("escolha pelo menos uma pasta para limpar".to_owned());
    }
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    if cfg.enabled {
        if let Err(e) = install_task(&cfg) {
            cfg.enabled = false;
            auto_clean::save_config(store, &cfg)?;
            return Err(e);
        }
    } else {
        remove_task()?;
    }
    auto_clean::save_config(store, &cfg)?;
    Ok(auto_clean_dto(store))
}

/// O que seria movido agora com a configuração salva. Não altera nada.
#[tauri::command]
#[specta::specta]
async fn auto_clean_preview(
    journal: State<'_, JournalState>,
) -> Result<Vec<AutoCleanPreviewDto>, String> {
    let cfg = {
        let guard = journal
            .0
            .lock()
            .map_err(|_| "armazenamento indisponível".to_owned())?;
        let store = guard
            .as_ref()
            .map_err(|e| format!("armazenamento indisponível ({e})"))?;
        auto_clean::load_config(store)
    };
    tauri::async_runtime::spawn_blocking(move || {
        let scanner = platform::file_scanner();
        klyn_services::autoclean::select(
            scanner.as_ref(),
            &cfg.categories,
            &env_var,
            now_ms() as u64,
            &|c| cfg.age_for(c),
        )
        .into_iter()
        .map(|s| AutoCleanPreviewDto {
            count: s.items.len() as f64,
            bytes: s.bytes() as f64,
            skipped_recent: f64::from(s.skipped_recent),
            sample: s.items.iter().take(10).map(|(p, _)| p.clone()).collect(),
            category: s.category,
        })
        .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Roda a limpeza automática agora, com a configuração salva (mesmo que esteja desligada).
#[tauri::command]
#[specta::specta]
async fn auto_clean_run_now(
    journal: State<'_, JournalState>,
    qdir: State<'_, QuarantineDir>,
) -> Result<AutoCleanLastDto, String> {
    let mut guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_mut()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    auto_clean::run_once(store, &qdir.0, true)
        .map(Into::into)
        .ok_or_else(|| "limpeza automática indisponível".to_owned())
}

/// Pastas da varredura rápida: onde costuma sobrar lixo (Temp, relatórios, Downloads).
fn quick_roots() -> Vec<String> {
    let mut roots: Vec<String> = klyn_core::cleanup::categories()
        .filter_map(|c| c.resolve(&env_var))
        .collect();
    if let Some(p) = env_var("USERPROFILE").or_else(|| env_var("HOME")) {
        roots.push(klyn_core::path::join(&p, "Downloads"));
    }
    roots.sort();
    roots.dedup();
    roots
}

fn file_hit(policy: &klyn_core::policy::Policy, b: klyn_services::scan::BigFile) -> FileHitDto {
    FileHitDto {
        blocked: dto::blocked_reason(policy, &b.path),
        path: b.path,
        size_bytes: b.size_bytes as f64,
        modified_ms: b.modified_ms.map(|m| m as f64),
        kind: b.kind.code().to_owned(),
    }
}

/// Compara as maiores pastas com as da varredura anterior do mesmo alvo (guardadas nas
/// configurações) e guarda as de agora para a próxima vez.
fn folder_growth_since_last(
    journal: &JournalState,
    key: &str,
    folders: &[klyn_services::scan::FolderSize],
) -> (Vec<dto::ScanGrowthDto>, Option<f64>) {
    const MIN_GROWTH: u64 = 100 * 1024 * 1024;
    let Ok(guard) = journal.0.lock() else {
        return (Vec::new(), None);
    };
    let Ok(store) = guard.as_ref() else {
        return (Vec::new(), None);
    };
    let key = format!("scan_folders:{}", key.to_lowercase());
    // Formato: primeira linha = instante (ms); depois uma pasta por linha, `bytes<TAB>caminho`.
    let previous: Option<(f64, Vec<(String, u64)>)> =
        store.get_setting(&key).ok().flatten().and_then(|v| {
            let mut lines = v.lines();
            let at = lines.next()?.parse::<f64>().ok()?;
            let rows = lines
                .filter_map(|l| {
                    let (b, p) = l.split_once('\t')?;
                    Some((p.to_owned(), b.parse::<u64>().ok()?))
                })
                .collect();
            Some((at, rows))
        });
    let current: Vec<(String, u64)> = folders.iter().map(|f| (f.path.clone(), f.bytes)).collect();
    let mut text = format!("{}\n", now_ms());
    for (p, b) in &current {
        text.push_str(&format!("{b}\t{p}\n"));
    }
    let _ = store.set_setting(&key, &text);
    match previous {
        Some((at, prev)) => (
            klyn_core::growth::folder_growth(&prev, &current, MIN_GROWTH)
                .into_iter()
                .take(20)
                .map(|g| dto::ScanGrowthDto {
                    path: g.path,
                    bytes: g.bytes as f64,
                    previous_bytes: g.previous_bytes as f64,
                })
                .collect(),
            Some(at),
        ),
        None => (Vec::new(), None),
    }
}

/// Eventos da varredura: o app mostra o andamento no canto e avisa quando termina.
const SCAN_STARTED_EVENT: &str = "klyn-scan-started";
const SCAN_FINISHED_EVENT: &str = "klyn-scan-finished";

/// Resumo do fim da varredura (vai no evento; o relatório completo vem de `full_scan_status`).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanFinishedDto {
    cancelled: bool,
    failed: bool,
    files: f64,
    bytes: f64,
}

impl ScanFinishedDto {
    fn from_outcome(outcome: &Result<klyn_services::scan::ScanReport, String>) -> Self {
        match outcome {
            Ok(r) => Self {
                cancelled: r.cancelled,
                failed: false,
                files: r.files as f64,
                bytes: r.bytes as f64,
            },
            Err(_) => Self {
                cancelled: false,
                failed: true,
                files: 0.0,
                bytes: 0.0,
            },
        }
    }
}

/// Mostra uma notificação do Windows. O texto vem da interface (já traduzido) e é escapado no
/// envio; falha (notificações desligadas, por exemplo) só vira erro devolvido, nunca trava nada.
#[tauri::command]
#[specta::specta]
fn notify_windows(title: String, body: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        let cut = |s: String| s.chars().take(200).collect::<String>();
        klyn_platform_windows::toast::show_toast(&cut(title), &cut(body))
    }
    #[cfg(target_os = "linux")]
    {
        let cut = |s: String| s.chars().take(200).collect::<String>();
        klyn_platform_linux::session::notify(&cut(title), &cut(body))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (title, body);
        Err("notificações não existem neste sistema".into())
    }
}

/// Varredura somente leitura: `quick`, `complete`, `disk` ou `custom`. Uma por vez.
#[tauri::command]
#[specta::specta]
async fn start_full_scan(
    request: ScanRequestDto,
    app: tauri::AppHandle,
    scan: State<'_, FullScan>,
    journal: State<'_, JournalState>,
) -> Result<(), String> {
    let (roots, duplicates) = match request.mode.as_str() {
        "quick" => (quick_roots(), false),
        "complete" => {
            let vols = platform::system_metrics()
                .and_then(|m| m.volumes())
                .map_err(|e| e.to_string())?;
            (vols.into_iter().map(|v| v.mount).collect(), true)
        }
        "disk" | "custom" => (
            vec![request.target.clone().ok_or("escolha o que varrer")?],
            true,
        ),
        _ => return Err("tipo de varredura desconhecido".to_owned()),
    };
    for r in &roots {
        klyn_core::path::NormalizedPath::parse(r).map_err(|e| format!("caminho inválido: {e}"))?;
    }
    if roots.is_empty() {
        return Err("nada para varrer neste computador".to_owned());
    }
    let (control, progress, status) = {
        let mut st = scan
            .0
            .lock()
            .map_err(|_| "estado indisponível".to_owned())?;
        if st.running {
            return Err("já existe uma varredura em andamento".to_owned());
        }
        st.running = true;
        st.started_ms = now_ms();
        st.report = None;
        st.disk_checked = true;
        st.control = Arc::new(klyn_services::walk::Control::default());
        st.progress = Arc::new(ScanProgress::default());
        st.status = Arc::new(klyn_services::scan::ScanStatus::default());
        (st.control.clone(), st.progress.clone(), st.status.clone())
    };
    let _ = app.emit(SCAN_STARTED_EVENT, ());
    let opts = klyn_services::scan::ScanOptions {
        roots,
        duplicates,
        old_before_ms: (now_ms() - 365.0 * 86_400_000.0).max(0.0) as u64,
    };
    let handle = tauri::async_runtime::spawn_blocking(move || {
        let scanner = platform::file_scanner();
        klyn_services::scan::scan(
            scanner.as_ref(),
            &klyn_platform::StdFileOpener,
            &opts,
            &control,
            &progress,
            &status,
        )
    });
    let outcome = handle.await.map_err(|e| e.to_string());
    let policy = platform::policy();
    let (growth, growth_since_ms) = match &outcome {
        Ok(r) if !r.cancelled && request.mode != "quick" => folder_growth_since_last(
            &journal,
            &format!(
                "{}:{}",
                request.mode,
                request.target.as_deref().unwrap_or("-")
            ),
            &r.big_folders,
        ),
        _ => (Vec::new(), None),
    };
    let finished = ScanFinishedDto::from_outcome(&outcome);
    let mut st = scan
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    st.running = false;
    st.report = outcome.ok().map(|r| ScanReportDto {
        growth,
        growth_since_ms,
        mode: request.mode,
        roots: r.roots,
        files: r.files as f64,
        bytes: r.bytes as f64,
        by_kind: r
            .by_kind
            .into_iter()
            .map(|k| dto::ScanKindDto {
                kind: k.kind.code().to_owned(),
                files: k.files as f64,
                bytes: k.bytes as f64,
            })
            .collect(),
        big_files: r
            .big_files
            .into_iter()
            .map(|b| file_hit(&policy, b))
            .collect(),
        big_folders: r
            .big_folders
            .into_iter()
            .map(|f| dto::ScanFolderDto {
                path: f.path,
                bytes: f.bytes as f64,
                files: f.files as f64,
            })
            .collect(),
        top_folders: r
            .top_folders
            .into_iter()
            .map(|f| dto::ScanFolderDto {
                path: f.path,
                bytes: f.bytes as f64,
                files: f.files as f64,
            })
            .collect(),
        old_files: r
            .old_files
            .into_iter()
            .map(|b| file_hit(&policy, b))
            .collect(),
        duplicates: r
            .duplicates
            .into_iter()
            .map(|d| dto::ScanDuplicateDto {
                size_bytes: d.size_bytes as f64,
                wasted_bytes: d.wasted() as f64,
                copies: d
                    .copies
                    .into_iter()
                    .map(|(path, m)| dto::ScanCopyDto {
                        blocked: dto::blocked_reason(&policy, &path),
                        path,
                        modified_ms: m.map(|m| m as f64),
                    })
                    .collect(),
            })
            .collect(),
        unreadable_dirs: r.unreadable_dirs as f64,
        skipped_links: r.skipped_links as f64,
        cancelled: r.cancelled,
        duplicates_checked: duplicates,
        finished_ms: Some(now_ms()),
    });
    if let Some(report) = &st.report {
        save_last_scan(&app, report);
    }
    drop(st);
    let _ = app.emit(SCAN_FINISHED_EVENT, finished);
    Ok(())
}

#[tauri::command]
#[specta::specta]
fn full_scan_status(
    app: tauri::AppHandle,
    scan: State<'_, FullScan>,
) -> Result<ScanStatusDto, String> {
    {
        let mut st = scan
            .0
            .lock()
            .map_err(|_| "estado indisponível".to_owned())?;
        if !st.running && st.report.is_none() && !st.disk_checked {
            st.disk_checked = true;
            st.report = load_last_scan(&app);
        }
    }
    scan_status_dto(&scan, true)
}

/// Guarda o relatório depois de a pessoa limpar ou mover arquivos da lista: a varredura continua
/// valendo, sem os itens que saíram, e é isso que fica salvo. Não toca em nenhum arquivo.
#[tauri::command]
#[specta::specta]
fn update_scan_report(
    report: ScanReportDto,
    app: tauri::AppHandle,
    scan: State<'_, FullScan>,
) -> Result<(), String> {
    let mut st = scan
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    if st.running {
        return Err("há uma varredura em andamento".to_owned());
    }
    save_last_scan(&app, &report);
    st.report = Some(report);
    Ok(())
}

/// Andamento da varredura sem o relatório (leve): é o que o indicador do canto consulta a cada segundo.
#[tauri::command]
#[specta::specta]
fn scan_activity(scan: State<'_, FullScan>) -> Result<ScanStatusDto, String> {
    scan_status_dto(&scan, false)
}

fn scan_status_dto(scan: &FullScan, with_report: bool) -> Result<ScanStatusDto, String> {
    use klyn_services::scan::Phase;
    let st = scan
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    Ok(ScanStatusDto {
        running: st.running,
        paused: st.control.paused.load(Ordering::Relaxed),
        phase: match st.status.phase() {
            Phase::Walking => "walking",
            Phase::Hashing => "hashing",
            Phase::Done => "done",
        }
        .to_owned(),
        files_seen: st.progress.files.load(Ordering::Relaxed) as f64,
        bytes_seen: st.progress.bytes.load(Ordering::Relaxed) as f64,
        groups_total: st.status.groups_total.load(Ordering::Relaxed) as f64,
        groups_done: st.status.hashed_files.load(Ordering::Relaxed) as f64,
        elapsed_ms: if st.running {
            now_ms() - st.started_ms
        } else {
            0.0
        },
        report: if with_report { st.report.clone() } else { None },
    })
}

/// Pausa ou retoma a varredura em andamento.
#[tauri::command]
#[specta::specta]
fn pause_full_scan(paused: bool, scan: State<'_, FullScan>) -> Result<(), String> {
    let st = scan
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    st.control.paused.store(paused, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
#[specta::specta]
fn cancel_full_scan(scan: State<'_, FullScan>) -> Result<(), String> {
    let st = scan
        .0
        .lock()
        .map_err(|_| "estado indisponível".to_owned())?;
    st.control.cancel.store(true, Ordering::Relaxed);
    Ok(())
}

/// Prazo da quarentena escolhido pelo usuário (padrão: 7 dias).
#[tauri::command]
#[specta::specta]
async fn get_quarantine_retention(journal: State<'_, JournalState>) -> Result<String, String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let value = match guard.as_ref() {
        Ok(store) => store
            .get_setting(QUARANTINE_KEY)
            .map_err(|e| e.to_string())?,
        Err(_) => None,
    };
    Ok(QuarantineRetention::from_code(value.as_deref())
        .code()
        .to_owned())
}

/// Grava o prazo da quarentena. Aceita só os códigos permitidos.
#[tauri::command]
#[specta::specta]
async fn set_quarantine_retention(
    code: String,
    journal: State<'_, JournalState>,
) -> Result<(), String> {
    let retention = QuarantineRetention::ALL
        .into_iter()
        .find(|r| r.code() == code)
        .ok_or_else(|| "prazo inválido".to_owned())?;
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    store
        .set_setting(QUARANTINE_KEY, retention.code())
        .map_err(|e| e.to_string())
}

fn read_destination(store: &Store) -> Result<klyn_core::cleanup::CleanupDestination, String> {
    let value = store
        .get_setting(DESTINATION_KEY)
        .map_err(|e| e.to_string())?;
    Ok(klyn_core::cleanup::CleanupDestination::from_code(
        value.as_deref(),
    ))
}

/// Destino da limpeza escolhido (padrão: quarentena).
#[tauri::command]
#[specta::specta]
async fn get_cleanup_destination(journal: State<'_, JournalState>) -> Result<String, String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let dest = match guard.as_ref() {
        Ok(store) => read_destination(store)?,
        Err(_) => klyn_core::cleanup::CleanupDestination::default(),
    };
    Ok(dest.code().to_owned())
}

/// Grava o destino da limpeza. Aceita só os códigos permitidos.
#[tauri::command]
#[specta::specta]
async fn set_cleanup_destination(
    code: String,
    journal: State<'_, JournalState>,
) -> Result<(), String> {
    let dest = klyn_core::cleanup::CleanupDestination::ALL
        .into_iter()
        .find(|d| d.code() == code)
        .ok_or_else(|| "destino inválido".to_owned())?;
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    store
        .set_setting(DESTINATION_KEY, dest.code())
        .map_err(|e| e.to_string())
}

/// O Klyn está configurado para abrir sempre como administrador (neste usuário)?
#[tauri::command]
#[specta::specta]
async fn get_run_as_admin() -> Result<bool, String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        Ok(klyn_platform_windows::run_as_admin_enabled(
            &exe.to_string_lossy(),
        ))
    }
    #[cfg(not(windows))]
    Ok(false)
}

/// Liga ou desliga "executar sempre como administrador". Vale na próxima abertura.
#[tauri::command]
#[specta::specta]
async fn set_run_as_admin(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        klyn_platform_windows::set_run_as_admin(&exe.to_string_lossy(), enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Err("disponível só no Windows".to_owned())
    }
}

/// Mede as categorias de limpeza documentadas (só leitura; nada é apagado).
#[tauri::command]
#[specta::specta]
async fn cleanup_overview() -> Result<Vec<CleanupCategoryDto>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let scanner = platform::file_scanner();
        let cancel = AtomicBool::new(false);
        let env = |name: &str| std::env::var(name).ok();
        klyn_services::cleanup_scan::measure_all(scanner.as_ref(), &env, &cancel)
            .into_iter()
            .map(CleanupCategoryDto::from)
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Lista os itens de uma categoria de limpeza para pré-visualização. Só leitura.
#[tauri::command]
#[specta::specta]
async fn cleanup_candidates(category: String) -> Result<Vec<CleanupCandidateDto>, String> {
    let cat = klyn_core::cleanup::category(&category).ok_or("categoria desconhecida")?;
    tauri::async_runtime::spawn_blocking(move || {
        let scanner = platform::file_scanner();
        let cancel = AtomicBool::new(false);
        let env = |name: &str| std::env::var(name).ok();
        klyn_services::cleanup_scan::list_candidates(scanner.as_ref(), cat, &env, &cancel)
            .into_iter()
            .map(CleanupCandidateDto::from)
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Ledger da quarentena sobre o banco (reserva antes de mexer no disco).
struct StoreLedger<'a>(&'a Store);

impl klyn_services::cleanup::QuarantineLedger for StoreLedger<'_> {
    fn reserve(&self, category: &str, original_path: &str, now_ms: i64) -> Result<i64, String> {
        self.0
            .quarantine_add(&klyn_store::NewQuarantine {
                created_at_ms: now_ms,
                category,
                original_path,
                stored_path: "",
                is_dir: false,
                size_bytes: 0,
            })
            .map_err(|e| e.to_string())
    }
    fn finish(&self, id: i64, stored_path: &str, is_dir: bool, bytes: u64) -> Result<(), String> {
        self.0
            .quarantine_finish(
                id,
                stored_path,
                is_dir,
                i64::try_from(bytes).unwrap_or(i64::MAX),
            )
            .map_err(|e| e.to_string())
    }
    fn discard(&self, id: i64) {
        let _ = self.0.quarantine_discard(id);
    }
}

fn retention_of(store: &Store) -> QuarantineRetention {
    QuarantineRetention::from_code(store.get_setting(QUARANTINE_KEY).ok().flatten().as_deref())
}

fn env_var(name: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    match name {
        // Pastas de sistema que dependem da máquina; o resto vem do ambiente.
        "KLYN_JOURNAL_DIR" => {
            let id = std::fs::read_to_string("/etc/machine-id").ok()?;
            let id = id.trim();
            let valid = id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit());
            return valid.then(|| format!("/var/log/journal/{id}"));
        }
        "KLYN_DNF_CACHE" => {
            return ["/var/cache/libdnf5", "/var/cache/dnf"]
                .into_iter()
                .find(|p| std::path::Path::new(p).is_dir())
                .map(str::to_owned);
        }
        _ => {}
    }
    std::env::var(name).ok()
}

/// Pré-visualização da limpeza: o que a política diz de cada item marcado. Não altera nada.
#[tauri::command]
#[specta::specta]
async fn cleanup_review(
    category: String,
    paths: Vec<String>,
    plans: State<'_, Plans>,
) -> Result<Vec<CleanupReviewItemDto>, String> {
    let plan = plan_for(&plans, &category, &paths)?;
    let policy = platform::policy();
    let review = plan.review(&policy);
    Ok(plan
        .items()
        .iter()
        .zip(review.items.iter())
        .map(|(item, r)| CleanupReviewItemDto {
            path: item.operation.target(),
            allowed: r.verdict == klyn_core::policy::Verdict::Allow,
            reason: (r.verdict != klyn_core::policy::Verdict::Allow)
                .then(|| format!("{:?}", r.verdict)),
        })
        .collect())
}

/// Monta o plano pela via certa: categorias comuns (quarentena) ou elevadas (administrador).
fn plan_for(
    plans: &Plans,
    category: &str,
    paths: &[String],
) -> Result<klyn_core::plan::Plan, String> {
    let elevated = klyn_core::cleanup::category(category).is_some_and(|c| c.needs_elevation);
    let r = if elevated {
        klyn_services::cleanup::plan_elevated_cleanup(&plans.0, category, paths, &env_var)
    } else {
        klyn_services::cleanup::plan_cleanup(&plans.0, category, paths, &env_var)
    };
    r.map_err(|e| e.to_string())
}

/// Limpeza que exige administrador (Windows\\Temp): o auxiliar elevado apaga de vez, depois da
/// pré-visualização e do UAC. Sem diário aberto, nada é feito. O resultado vem do auxiliar.
#[tauri::command]
#[specta::specta]
async fn cleanup_run_elevated(
    category: String,
    paths: Vec<String>,
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
) -> Result<CleanupRunDto, String> {
    let mut guard = journal
        .0
        .lock()
        .map_err(|_| "diário indisponível".to_owned())?;
    let store = guard
        .as_mut()
        .map_err(|e| format!("diário indisponível; nada foi limpo ({e})"))?;
    if read_destination(store)? != klyn_core::cleanup::CleanupDestination::Permanent {
        return Err(
            "esta limpeza apaga de vez; habilite a exclusão permanente nas Configurações"
                .to_owned(),
        );
    }
    let plan = plan_for(&plans, &category, &paths)?;
    let elevation = platform::elevation();
    let (approved, result) =
        klyn_services::cleanup::run_elevated(plan, &platform::policy(), elevation.as_ref())
            .map_err(|e| e.to_string())?;
    let now = now_ms() as i64;
    let journaled = store.journal_record(&approved, &result, now).is_ok();
    let items = result
        .items()
        .iter()
        .map(|o| {
            let path = approved
                .plan()
                .items()
                .iter()
                .find(|i| i.id == o.item_id)
                .map(|i| i.operation.target())
                .unwrap_or_default();
            let (status, detail) = match &o.status {
                klyn_core::plan::ItemStatus::Succeeded => ("deleted", None),
                klyn_core::plan::ItemStatus::Skipped => ("skipped", None),
                klyn_core::plan::ItemStatus::Failed { detail, .. } => ("failed", detail.clone()),
            };
            CleanupItemResultDto {
                path,
                status: status.to_owned(),
                detail,
            }
        })
        .collect();
    Ok(CleanupRunDto { items, journaled })
}

/// Limpa os itens marcados movendo-os para a quarentena (nada é apagado de vez). Sem diário
/// aberto, nada é feito.
#[tauri::command]
#[specta::specta]
async fn cleanup_run(
    category: String,
    paths: Vec<String>,
    // Destino escolhido no pop-up de "Ver itens" (`quarantine` ou `permanent`). Sem valor,
    // vale o destino das Configurações.
    destination_override: Option<String>,
    plans: State<'_, Plans>,
    journal: State<'_, JournalState>,
    qdir: State<'_, QuarantineDir>,
) -> Result<CleanupRunDto, String> {
    let mut guard = journal
        .0
        .lock()
        .map_err(|_| "diário indisponível".to_owned())?;
    let store = guard
        .as_mut()
        .map_err(|e| format!("diário indisponível; nada foi limpo ({e})"))?;
    let destination = match destination_override.as_deref() {
        Some("permanent") => klyn_core::cleanup::CleanupDestination::Permanent,
        Some(_) => klyn_core::cleanup::CleanupDestination::Quarantine,
        None => read_destination(store)?,
    };
    let permanent = destination == klyn_core::cleanup::CleanupDestination::Permanent;
    let recycle = destination == klyn_core::cleanup::CleanupDestination::Recycle;
    if !permanent && !recycle && qdir.0.is_empty() {
        return Err("pasta da quarentena indisponível; nada foi limpo".to_owned());
    }
    let plan = klyn_services::cleanup::plan_cleanup(&plans.0, &category, &paths, &env_var)
        .map_err(|e| e.to_string())?;
    let now = now_ms() as i64;
    let (approved, result) = if permanent {
        klyn_services::cleanup::delete_plan(plan, &platform::policy(), &platform::delete_path)
            .map_err(|e| e.to_string())?
    } else if recycle {
        klyn_services::cleanup::delete_plan(plan, &platform::policy(), &platform::recycle_path)
            .map_err(|e| e.to_string())?
    } else {
        let fs = platform::quarantine_fs();
        let ledger = StoreLedger(store);
        klyn_services::cleanup::quarantine_plan(
            plan,
            &category,
            &platform::policy(),
            fs.as_ref(),
            &ledger,
            &qdir.0,
            now,
        )
        .map_err(|e| e.to_string())?
    };
    platform::after_cleanup(&category);
    let journaled = store.journal_record(&approved, &result, now).is_ok();
    let items = result
        .items()
        .iter()
        .map(|o| {
            let path = approved
                .plan()
                .items()
                .iter()
                .find(|i| i.id == o.item_id)
                .map(|i| i.operation.target())
                .unwrap_or_default();
            let (status, detail) = match &o.status {
                klyn_core::plan::ItemStatus::Succeeded => {
                    let s = if permanent {
                        "deleted"
                    } else if recycle {
                        "recycled"
                    } else {
                        "quarantined"
                    };
                    (s, None)
                }
                klyn_core::plan::ItemStatus::Skipped => ("skipped", None),
                klyn_core::plan::ItemStatus::Failed { detail, .. } => ("failed", detail.clone()),
            };
            CleanupItemResultDto {
                path,
                status: status.to_owned(),
                detail,
            }
        })
        .collect();
    Ok(CleanupRunDto { items, journaled })
}

/// Apaga de vez o que passou do prazo da quarentena e devolve o que continua guardado.
#[tauri::command]
#[specta::specta]
async fn quarantine_list(
    journal: State<'_, JournalState>,
    qdir: State<'_, QuarantineDir>,
) -> Result<Vec<QuarantineItemDto>, String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    let retention = retention_of(store);
    let now = now_ms() as i64;
    let fs = platform::quarantine_fs();
    let cutoff = now - i64::try_from(retention.millis()).unwrap_or(i64::MAX);
    for rec in store
        .quarantine_expired(cutoff)
        .map_err(|e| e.to_string())?
    {
        match klyn_services::cleanup::purge(fs.as_ref(), &qdir.0, &rec.stored_path) {
            Ok(()) => {
                let _ = store.quarantine_set_state(rec.id, "purged");
                let _ = store.journal_event(
                    now,
                    "quarantine_purge",
                    &rec.original_path,
                    "succeeded",
                    None,
                );
            }
            Err(e) => {
                let _ = store.journal_event(
                    now,
                    "quarantine_purge",
                    &rec.original_path,
                    "failed",
                    Some(&e),
                );
            }
        }
    }
    let ms = i64::try_from(retention.millis()).unwrap_or(i64::MAX);
    Ok(store
        .quarantine_stored()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|r| QuarantineItemDto {
            id: r.id as f64,
            category: r.category,
            original_path: r.original_path,
            is_dir: r.is_dir,
            size_bytes: r.size_bytes as f64,
            created_at_ms: r.created_at_ms as f64,
            expires_at_ms: (r.created_at_ms + ms) as f64,
        })
        .collect())
}

/// Devolve um item guardado ao lugar de origem, sem sobrescrever nada.
#[tauri::command]
#[specta::specta]
async fn quarantine_restore(id: f64, journal: State<'_, JournalState>) -> Result<(), String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    let id = id as i64;
    let rec = store
        .quarantine_get(id)
        .map_err(|e| e.to_string())?
        .filter(|r| r.state == "stored")
        .ok_or("item não encontrado na quarentena")?;
    let fs = platform::quarantine_fs();
    let outcome = klyn_services::cleanup::restore(
        fs.as_ref(),
        &platform::policy(),
        &rec.stored_path,
        &rec.original_path,
    );
    let _ = store.journal_event(
        now_ms() as i64,
        "quarantine_restore",
        &rec.original_path,
        if outcome.is_ok() {
            "succeeded"
        } else {
            "failed"
        },
        outcome.as_ref().err().map(String::as_str),
    );
    outcome?;
    store
        .quarantine_set_state(id, "restored")
        .map_err(|e| e.to_string())
}

/// Apaga de vez itens da quarentena escolhidos (não dá para desfazer). Devolve quantos foram
/// apagados e os motivos das falhas; um item que falha não impede os outros.
#[tauri::command]
#[specta::specta]
async fn quarantine_purge(
    ids: Vec<f64>,
    journal: State<'_, JournalState>,
    qdir: State<'_, QuarantineDir>,
) -> Result<dto::PurgeResultDto, String> {
    let guard = journal
        .0
        .lock()
        .map_err(|_| "armazenamento indisponível".to_owned())?;
    let store = guard
        .as_ref()
        .map_err(|e| format!("armazenamento indisponível ({e})"))?;
    let fs = platform::quarantine_fs();
    let now = now_ms() as i64;
    let (mut purged, mut bytes, mut failures) = (0u32, 0u64, Vec::new());
    for id in ids {
        let id = id as i64;
        let Some(rec) = store
            .quarantine_get(id)
            .map_err(|e| e.to_string())?
            .filter(|r| r.state == "stored")
        else {
            continue;
        };
        match klyn_services::cleanup::purge(fs.as_ref(), &qdir.0, &rec.stored_path) {
            Ok(()) => {
                let _ = store.quarantine_set_state(id, "purged");
                let _ = store.journal_event(
                    now,
                    "quarantine_purge",
                    &rec.original_path,
                    "succeeded",
                    Some("pedido pelo usuário"),
                );
                purged += 1;
                bytes += u64::try_from(rec.size_bytes).unwrap_or(0);
            }
            Err(e) => {
                let _ = store.journal_event(
                    now,
                    "quarantine_purge",
                    &rec.original_path,
                    "failed",
                    Some(&e),
                );
                failures.push(format!("{}: {e}", rec.original_path));
            }
        }
    }
    Ok(dto::PurgeResultDto {
        purged: f64::from(purged),
        bytes: bytes as f64,
        failures,
    })
}

/// Procura possíveis resíduos de aplicativos desinstalados. Só leitura; nada é apagado.
#[tauri::command]
#[specta::specta]
async fn residue_candidates() -> Result<Vec<ResidueDto>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let scanner = platform::file_scanner();
        let apps = platform::app_inventory();
        let cancel = AtomicBool::new(false);
        klyn_services::residue_scan::find_residues(
            scanner.as_ref(),
            apps.as_ref(),
            &env_var,
            now_ms() as u64,
            &cancel,
        )
        .map(|v| v.into_iter().map(ResidueDto::from).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Pastas que provavelmente sobraram de um app recém-desinstalado. Só leitura; nada é apagado.
#[tauri::command]
#[specta::specta]
async fn app_residues(
    app_name: String,
    install_location: Option<String>,
) -> Result<Vec<ResidueDto>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let scanner = platform::file_scanner();
        let apps = platform::app_inventory();
        let cancel = AtomicBool::new(false);
        klyn_services::residue_scan::find_app_residues(
            scanner.as_ref(),
            apps.as_ref(),
            &env_var,
            &app_name,
            install_location.as_deref(),
            now_ms() as u64,
            &cancel,
        )
        .map(|v| v.into_iter().map(ResidueDto::from).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![
        set_window_visible,
        get_close_to_tray,
        set_close_to_tray,
        hide_to_tray,
        quit_app,
        set_tray_labels,
        stream_cpu,
        stream_snapshot,
        list_processes,
        list_startup_items,
        list_installed_apps,
        list_services,
        set_service_start_mode,
        restore_service_start_mode,
        set_startup_item_enabled,
        get_hardware,
        get_disk_health,
        get_disk_health_privileged,
        get_critical_events,
        get_battery,
        mangohud::mangohud_status,
        mangohud::mangohud_preview,
        mangohud::mangohud_save,
        create_restore_point,
        review_uninstall_app,
        uninstall_app,
        review_end_process,
        end_process,
        recent_activity,
        memory_detail,
        list_volumes,
        start_storage_scan,
        storage_status,
        start_file_search,
        quarantine_purge,
        auto_clean_get,
        auto_clean_set,
        auto_clean_preview,
        auto_clean_run_now,
        disk_growth,
        start_full_scan,
        full_scan_status,
        update_scan_report,
        scan_activity,
        notify_windows,
        pause_full_scan,
        cancel_full_scan,
        file_search_status,
        cancel_file_search,
        cancel_storage_scan,
        get_quarantine_retention,
        get_cleanup_destination,
        set_cleanup_destination,
        set_quarantine_retention,
        cleanup_overview,
        cleanup_candidates,
        cleanup_review,
        cleanup_run,
        cleanup_run_elevated,
        quarantine_list,
        quarantine_restore,
        residue_candidates,
        app_residues,
        get_run_as_admin,
        set_run_as_admin,
        memory_relief_candidates,
        memory_relief_apply,
        temperatures,
        open_sensor_page,
        focus::focus_get,
        focus::focus_set_config,
        focus::focus_start,
        focus::focus_stop,
        bg_alerts::bg_alerts_get,
        bg_alerts::bg_alerts_set,
        game_session::game_sessions_get,
        game_session::game_sessions_set_enabled,
        game_session::game_session_delete,
        game_session::game_sessions_clear,
        overlay::overlay_get,
        overlay::overlay_set,
        procactions::process_action,
        procactions::trim_review,
        procactions::trim_apply,
        io::io_rates,
        gpuproc::gpu_processes,
        open_item_folder,
        move_files_verified
    ])
}

/// Caminho do arquivo de tipos TypeScript gerado, relativo a `src-tauri`.
const BINDINGS_PATH: &str = "../src/bindings.ts";

pub fn run() {
    // Modo sem janela da limpeza automática: não inicia a interface.
    if std::env::args().skip(1).any(|a| a == "--auto-clean") {
        std::process::exit(auto_clean::run_headless());
    }
    let builder = builder();

    #[cfg(debug_assertions)]
    if let Err(e) = builder.export(Typescript::default(), BINDINGS_PATH) {
        eprintln!("não foi possível exportar os tipos TypeScript: {e}");
    }

    let state = SamplingState {
        visible: Arc::new(AtomicBool::new(true)),
    };

    let tray_state = tray::TrayState::load(None);
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(unused_mut))]
    let mut tauri_builder = tauri::Builder::default();
    #[cfg(any(windows, target_os = "linux"))]
    {
        // Abrir o Klyn de novo (atalho, menu Iniciar) traz a janela já aberta ou escondida na
        // bandeja, em vez de iniciar uma segunda cópia.
        tauri_builder = tauri_builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::show_main(app);
        }));
    }
    let result = tauri_builder
        .manage(state)
        .manage(tray_state.clone())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                if window.label() == "main" {
                    overlay::close(window.app_handle());
                }
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let tray = window.state::<tray::TrayState>();
                if window.label() != "main" || !tray.is_enabled() {
                    return;
                }
                api.prevent_close();
                if tray.notice_seen.load(Ordering::Relaxed) {
                    #[cfg(any(windows, target_os = "linux"))]
                    tray::hide_main(window.app_handle());
                } else {
                    let _ = window.emit(tray::CLOSE_NOTICE_EVENT, ());
                }
            }
        })
        .manage(Plans::default())
        .manage(focus::FocusState::default())
        .manage(game_session::GameSessionState::default())
        .manage(procactions::ProcActions::default())
        .manage(io::IoState::default())
        .manage(gpuproc::GpuProcState::default())
        .manage(ProcessCpu::default())
        .manage(StorageScan::default())
        .manage(FileSearch::default())
        .manage(FullScan::default())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            let journal = open_journal(app.handle());
            // Opções da bandeja guardadas no banco (se ele abriu); o padrão vale se não abriu.
            let saved = tray::TrayState::load(journal.as_ref().ok());
            let tray = app.state::<tray::TrayState>();
            tray.enabled
                .store(saved.enabled.load(Ordering::Relaxed), Ordering::Relaxed);
            tray.notice_seen
                .store(saved.notice_seen.load(Ordering::Relaxed), Ordering::Relaxed);
            app.manage(JournalState(Mutex::new(journal)));
            // No Windows o ícone fica sempre; no Linux só quando a pessoa ligou a opção.
            #[cfg(any(windows, target_os = "linux"))]
            if cfg!(windows) || tray.enabled.load(Ordering::Relaxed) {
                tray::install(
                    app.handle(),
                    &app.state::<tray::TrayState>(),
                    ("Abrir", "Sair", "Klyn"),
                );
            }
            let qdir = app
                .path()
                .app_data_dir()
                .map(|d| d.join("quarantine").to_string_lossy().into_owned())
                .unwrap_or_default();
            app.manage(QuarantineDir(qdir));
            focus::boot(app.handle());
            bg_alerts::boot(app.handle());
            game_session::boot(app.handle());
            overlay::boot(app.handle());
            procactions::boot(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!());

    if let Err(e) = result {
        eprintln!("erro ao executar o Klyn: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paging_peak_keeps_the_highest_reading_and_never_invents_one() {
        assert_eq!(note_paging_peak(None), None);
        assert_eq!(note_paging_peak(Some(f64::NAN)), None);
        assert_eq!(note_paging_peak(Some(0.0)), Some(0.0));
        assert_eq!(note_paging_peak(Some(120.5)), Some(120.5));
        assert_eq!(note_paging_peak(Some(30.0)), Some(120.5));
        assert_eq!(note_paging_peak(None), Some(120.5));
    }

    /// Regenera `src/bindings.ts`. O CI roda `git diff --exit-code` depois dos testes, então os
    /// tipos da interface nunca divergem do contrato em Rust.
    #[test]
    fn export_typescript_bindings() {
        builder()
            .export(Typescript::default(), BINDINGS_PATH)
            .expect("falha ao exportar os tipos TypeScript");
    }
}

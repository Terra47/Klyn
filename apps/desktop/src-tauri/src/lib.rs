//! Shell Tauri do Klyn: apenas comandos e eventos finos sobre o núcleo.

mod dto;
mod platform;

use dto::{CpuSample, GpuDto, MemoryDto, ProcessDto, Reading, Snapshot, VolumeDto};
use specta_typescript::Typescript;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::ipc::Channel;
use tauri::State;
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

/// Informa ao núcleo se a janela está visível, para reduzir a amostragem quando não está.
#[tauri::command]
#[specta::specta]
fn set_window_visible(visible: bool, state: State<'_, SamplingState>) {
    state.visible.store(visible, Ordering::Relaxed);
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

        let sample = metrics.cpu_usage().map_err(|e| e.to_string())?;
        // Se a interface fechou o canal, encerra a transmissão.
        if on_sample.send(CpuSample::from(sample)).is_err() {
            return Ok(());
        }
    }
}

/// A leitura de GPU espera 300 ms entre duas coletas; por isso roda a cada N amostras,
/// fora do laço principal, e o último valor lido é reaproveitado.
const GPU_EVERY: u32 = 3;

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

/// Transmite o pacote completo do Painel (CPU, memória, GPU, uptime, volumes).
#[tauri::command]
#[specta::specta]
async fn stream_snapshot(
    on_snapshot: Channel<Snapshot>,
    state: State<'_, SamplingState>,
) -> Result<(), String> {
    let metrics = platform::system_metrics().map_err(|e| e.to_string())?;
    let visible = state.visible.clone();
    let mut gpu: Option<GpuDto> = None;
    let mut tick: u32 = 0;

    loop {
        let interval = if visible.load(Ordering::Relaxed) {
            VISIBLE_INTERVAL
        } else {
            HIDDEN_INTERVAL
        };
        tokio::time::sleep(interval).await;

        if tick.is_multiple_of(GPU_EVERY) {
            let read = tauri::async_runtime::spawn_blocking(|| platform::gpu_source().gpu_usage())
                .await
                .map_err(|e| e.to_string())?;
            gpu = Some(match read {
                Ok(g) => GpuDto::from(g),
                Err(e) => GpuDto {
                    utilization: Reading::unavailable(e.to_string()),
                    source: "—".into(),
                },
            });
        }
        tick = tick.wrapping_add(1);

        let cpu = CpuSample::from(metrics.cpu_usage().map_err(|e| e.to_string())?);
        let memory = match metrics.memory() {
            Ok(m) => MemoryDto::from_info(m),
            Err(e) => MemoryDto::unavailable(e.to_string()),
        };
        let uptime_seconds = match metrics.uptime() {
            Ok(u) => Reading::available(u.seconds as f64),
            Err(e) => Reading::unavailable(e.to_string()),
        };
        let (volumes, volumes_unavailable_reason) = match metrics.volumes() {
            Ok(v) => (v.into_iter().map(VolumeDto::from).collect(), None),
            Err(e) => (Vec::new(), Some(e.to_string())),
        };

        let snapshot = Snapshot {
            timestamp_ms: now_ms(),
            cpu,
            memory,
            gpu: gpu.clone(),
            uptime_seconds,
            volumes,
            volumes_unavailable_reason,
        };
        if on_snapshot.send(snapshot).is_err() {
            return Ok(());
        }
    }
}

/// Lista os processos agora. A coleta roda fora da thread de interface.
#[tauri::command]
#[specta::specta]
async fn list_processes() -> Result<Vec<ProcessDto>, String> {
    tauri::async_runtime::spawn_blocking(|| platform::process_source().processes())
        .await
        .map_err(|e| e.to_string())?
        .map(|list| list.into_iter().map(ProcessDto::from).collect())
        .map_err(|e| e.to_string())
}

fn builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![
        set_window_visible,
        stream_cpu,
        stream_snapshot,
        list_processes
    ])
}

/// Caminho do arquivo de tipos TypeScript gerado, relativo a `src-tauri`.
const BINDINGS_PATH: &str = "../src/bindings.ts";

pub fn run() {
    let builder = builder();

    #[cfg(debug_assertions)]
    if let Err(e) = builder.export(Typescript::default(), BINDINGS_PATH) {
        eprintln!("não foi possível exportar os tipos TypeScript: {e}");
    }

    let state = SamplingState {
        visible: Arc::new(AtomicBool::new(true)),
    };

    let result = tauri::Builder::default()
        .manage(state)
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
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

    /// Regenera `src/bindings.ts`. O CI roda `git diff --exit-code` depois dos testes, então os
    /// tipos da interface nunca divergem do contrato em Rust.
    #[test]
    fn export_typescript_bindings() {
        builder()
            .export(Typescript::default(), BINDINGS_PATH)
            .expect("falha ao exportar os tipos TypeScript");
    }
}

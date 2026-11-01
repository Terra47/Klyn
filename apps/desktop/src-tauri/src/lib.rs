//! Shell Tauri do Klyn: apenas comandos e eventos finos sobre o núcleo.

mod dto;
mod platform;

use dto::CpuSample;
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

fn builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![set_window_visible, stream_cpu])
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

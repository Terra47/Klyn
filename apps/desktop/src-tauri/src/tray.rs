//! Fechar pelo X deixa o Klyn em segundo plano, com um ícone na bandeja do Windows
//! ("Mostrar ícones ocultos"). O menu do ícone tem "Abrir" e "Sair" (sai de verdade).
//! No Windows vem ligado; no Linux vem desligado (muitos ambientes não mostram bandeja) e se
//! liga nas Configurações. Em outros sistemas o X continua fechando o programa.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use klyn_store::Store;

/// Chave da opção "fechar pelo X mantém em segundo plano" (ligada por padrão).
pub const CLOSE_TO_TRAY_KEY: &str = "close_to_tray";
/// Chave: o aviso explicando o segundo plano já foi mostrado.
pub const NOTICE_SEEN_KEY: &str = "tray_notice_seen";

/// Evento enviado à interface quando o X é clicado pela primeira vez.
pub const CLOSE_NOTICE_EVENT: &str = "klyn-close-notice";

/// Estado lido de forma síncrona no evento de fechar a janela.
#[derive(Clone)]
pub struct TrayState {
    pub enabled: Arc<AtomicBool>,
    pub notice_seen: Arc<AtomicBool>,
}

impl TrayState {
    pub fn load(store: Option<&Store>) -> Self {
        let read = |key: &str| {
            store
                .and_then(|s| s.get_setting(key).ok().flatten())
                .map(|v| v == "1")
        };
        Self {
            enabled: Arc::new(AtomicBool::new(
                read(CLOSE_TO_TRAY_KEY).unwrap_or(cfg!(windows)),
            )),
            notice_seen: Arc::new(AtomicBool::new(read(NOTICE_SEEN_KEY).unwrap_or(false))),
        }
    }

    pub fn is_enabled(&self) -> bool {
        cfg!(any(windows, target_os = "linux")) && self.enabled.load(Ordering::Relaxed)
    }
}

/// Grava uma opção "0"/"1" sem bloquear a interface se o diário estiver indisponível.
pub fn save_flag(journal: &Mutex<Result<Store, String>>, key: &str, value: bool) {
    if let Ok(guard) = journal.lock() {
        if let Ok(store) = guard.as_ref() {
            let _ = store.set_setting(key, if value { "1" } else { "0" });
        }
    }
}

#[cfg(any(windows, target_os = "linux"))]
pub use windows_impl::{hide_main, install, relabel, show_main};

#[cfg(any(windows, target_os = "linux"))]
mod windows_impl {
    use super::*;
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Manager};

    fn set_visible(app: &AppHandle, visible: bool) {
        if let Some(flag) = app.try_state::<crate::SamplingState>() {
            flag.visible.store(visible, Ordering::Relaxed);
        }
    }

    pub fn show_main(app: &AppHandle) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        set_visible(app, true);
    }

    pub fn hide_main(app: &AppHandle) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
        // Com a janela oculta a amostragem cai para a frequência baixa.
        set_visible(app, false);
    }

    fn menu(app: &AppHandle, open: &str, quit: &str) -> Result<Menu<tauri::Wry>, String> {
        let open =
            MenuItem::with_id(app, "open", open, true, None::<&str>).map_err(|e| e.to_string())?;
        let quit =
            MenuItem::with_id(app, "quit", quit, true, None::<&str>).map_err(|e| e.to_string())?;
        Menu::with_items(app, &[&open, &quit]).map_err(|e| e.to_string())
    }

    /// Troca os textos do menu e da dica quando o idioma muda.
    pub fn relabel(app: &AppHandle, open: &str, quit: &str, tip: &str) {
        if let Some(tray) = app.tray_by_id("klyn") {
            if let Ok(m) = menu(app, open, quit) {
                let _ = tray.set_menu(Some(m));
            }
            let _ = tray.set_tooltip(Some(tip));
        }
    }

    /// Cria o ícone e o menu. Falha de criação não impede o Klyn de abrir: sem ícone, o X volta
    /// a fechar (a opção é desligada em memória para ninguém perder o programa escondido).
    pub fn install(app: &AppHandle, state: &TrayState, labels: (&str, &str, &str)) {
        // Sem host de bandeja (GNOME sem extensão) o ícone não aparece e o Klyn ficaria escondido
        // sem caminho de volta: o X volta a fechar o programa.
        #[cfg(target_os = "linux")]
        if klyn_platform_linux::session::tray_host_available() == Some(false) {
            eprintln!("a sessão não tem bandeja do sistema; o X vai fechar o Klyn");
            state.enabled.store(false, Ordering::Relaxed);
            return;
        }
        let built = || -> Result<(), String> {
            let menu = menu(app, labels.0, labels.1)?;
            let icon = app
                .default_window_icon()
                .cloned()
                .ok_or_else(|| "sem ícone do aplicativo".to_string())?;
            TrayIconBuilder::with_id("klyn")
                .icon(icon)
                .tooltip(labels.2)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main(app),
                    "quit" => {
                        crate::focus::shutdown(app);
                        crate::procactions::shutdown(app);
                        app.exit(0)
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)
                .map_err(|e| e.to_string())?;
            Ok(())
        };
        // No Linux a biblioteca do indicador pode faltar e a criação do ícone entra em pânico:
        // o Klyn abre mesmo assim, só sem o ícone.
        let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(built))
            .unwrap_or_else(|_| Err("biblioteca do indicador de bandeja ausente".to_owned()));
        if let Err(e) = built {
            eprintln!("não foi possível criar o ícone da bandeja: {e}");
            state.enabled.store(false, Ordering::Relaxed);
        }
    }
}

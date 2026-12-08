//! Notificação do Windows (toast) só com a API do próprio sistema: sem plugin e sem processo extra.
//! O app precisa de um AppUserModelID registrado para o Windows aceitar o toast; o instalador cria
//! o atalho com ele e, por garantia, o registro do usuário (`HKCU\Software\Classes\AppUserModelId`)
//! é preenchido aqui, o que também cobre a execução fora do instalador.

use crate::registry::set_string_hkcu;
use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

/// Mesmo `identifier` do `tauri.conf.json`.
pub const APP_ID: &str = "app.klyn.desktop";

fn escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Monta o XML do toast. Texto sempre escapado: nunca vira marcação.
pub fn toast_xml(title: &str, body: &str) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(title),
        escape(body)
    )
}

/// Mostra uma notificação do Windows. Erro (ex.: notificações desligadas pelo usuário) não é grave.
pub fn show_toast(title: &str, body: &str) -> Result<(), String> {
    let key = format!(r"Software\Classes\AppUserModelId\{APP_ID}");
    // Sem este nome o Windows 10 descarta o toast de um app que não passou pelo atalho do instalador.
    let _ = set_string_hkcu(&key, "DisplayName", "Klyn");
    let doc = XmlDocument::new().map_err(|e| e.to_string())?;
    doc.LoadXml(&HSTRING::from(toast_xml(title, body)))
        .map_err(|e| e.to_string())?;
    let toast = ToastNotification::CreateToastNotification(&doc).map_err(|e| e.to_string())?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))
        .map_err(|e| e.to_string())?
        .Show(&toast)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped_and_never_becomes_markup() {
        let x = toast_xml("A <b>&", "\"x\"\u{7}");
        assert!(x.contains("A &lt;b&gt;&amp;"));
        assert!(x.contains("&quot;x&quot;"));
        assert!(!x.contains("<b>"));
    }

    /// No runner do CI (sem usuário na tela) o Windows pode recusar; o teste só prova que o caminho
    /// de código roda sem travar nem entrar em pânico.
    #[test]
    fn showing_a_toast_does_not_panic() {
        let _ = show_toast("Klyn", "teste");
    }
}

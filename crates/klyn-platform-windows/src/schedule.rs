//! Tarefa da limpeza automática no Agendador de Tarefas do Windows, por usuário e sem elevação.
//! Usa `schtasks.exe` (do próprio Windows) com argumentos fixos: nada vindo da interface entra na
//! linha de comando além do caminho do executável, que vai dentro do XML já escapado.

use std::os::windows::process::CommandExt;
use std::process::Command;

/// Nome da tarefa (pasta "Klyn" no Agendador).
pub const TASK_NAME: &str = r"Klyn\Limpeza automatica";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn schtasks(args: &[&str]) -> Result<std::process::Output, String> {
    Command::new("schtasks.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("não foi possível chamar o Agendador de Tarefas: {e}"))
}

fn text(out: &std::process::Output) -> String {
    let mut s = String::from_utf8_lossy(&out.stderr).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stdout));
    s.trim().to_owned()
}

/// Cria (ou substitui) a tarefa a partir da definição XML.
pub fn install_named(name: &str, xml: &str) -> Result<(), String> {
    // O Agendador lê o XML em UTF-16 com marca de ordem de bytes.
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    let path = std::env::temp_dir().join(format!("klyn-task-{}.xml", std::process::id()));
    std::fs::write(&path, bytes).map_err(|e| format!("não foi possível preparar a tarefa: {e}"))?;
    let out = schtasks(&[
        "/Create",
        "/TN",
        name,
        "/XML",
        &path.to_string_lossy(),
        "/F",
    ]);
    let _ = std::fs::remove_file(&path);
    let out = out?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("o Agendador recusou a tarefa: {}", text(&out)))
    }
}

/// A tarefa existe para o usuário atual?
pub fn exists_named(name: &str) -> bool {
    schtasks(&["/Query", "/TN", name]).is_ok_and(|o| o.status.success())
}

/// Remove a tarefa. Não é erro ela já não existir.
pub fn remove_named(name: &str) -> Result<(), String> {
    if !exists_named(name) {
        return Ok(());
    }
    let out = schtasks(&["/Delete", "/TN", name, "/F"])?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("não foi possível remover a tarefa: {}", text(&out)))
    }
}

pub fn install(xml: &str) -> Result<(), String> {
    install_named(TASK_NAME, xml)
}
pub fn exists() -> bool {
    exists_named(TASK_NAME)
}
pub fn remove() -> Result<(), String> {
    remove_named(TASK_NAME)
}

//! Janela ativa e estado de tela cheia via protocolo X11 direto (crate `x11rb`), sem chamar o
//! binário externo `xprop`. Só funciona em sessões X11 (ou XWayland); no Wayland puro não há
//! forma padrão de perguntar isso e as funções aqui simplesmente não conseguem conectar.

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
use x11rb::rust_connection::RustConnection;

const NET_ACTIVE_WINDOW: &str = "_NET_ACTIVE_WINDOW";
const NET_WM_STATE: &str = "_NET_WM_STATE";
const NET_WM_STATE_FULLSCREEN: &str = "_NET_WM_STATE_FULLSCREEN";
const NET_WM_PID: &str = "_NET_WM_PID";

fn connect() -> Option<(RustConnection, u32)> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen_num)?.root;
    Some((conn, root))
}

fn atom(conn: &RustConnection, name: &str) -> Option<u32> {
    conn.intern_atom(false, name.as_bytes())
        .ok()?
        .reply()
        .ok()
        .map(|r| r.atom)
}

/// Lê uma propriedade de 32 bits (janela, átomo ou cardinal) como lista de `u32`.
fn property_u32s(conn: &RustConnection, window: u32, property: u32) -> Option<Vec<u32>> {
    let reply = conn
        .get_property(false, window, property, AtomEnum::ANY, 0, 32)
        .ok()?
        .reply()
        .ok()?;
    reply.value32().map(|it| it.collect())
}

/// Id da janela em foco, ou `None` sem sessão X11 ou sem janela ativa.
fn active_window(conn: &RustConnection, root: u32) -> Option<u32> {
    let property = atom(conn, NET_ACTIVE_WINDOW)?;
    let id = *property_u32s(conn, root, property)?.first()?;
    (id != 0).then_some(id)
}

/// A janela ativa está em tela cheia? Só no X11; no Wayland a resposta é `false`, sem fingir.
pub fn fullscreen_active() -> bool {
    let Some((conn, root)) = connect() else {
        return false;
    };
    let Some(window) = active_window(&conn, root) else {
        return false;
    };
    let Some(state_prop) = atom(&conn, NET_WM_STATE) else {
        return false;
    };
    let Some(fullscreen_atom) = atom(&conn, NET_WM_STATE_FULLSCREEN) else {
        return false;
    };
    property_u32s(&conn, window, state_prop).is_some_and(|states| states.contains(&fullscreen_atom))
}

/// Nome (`/proc/<pid>/comm`) do programa dono da janela ativa. Só no X11; no Wayland a resposta
/// é `None`, sem fingir.
pub fn active_window_program() -> Option<String> {
    let (conn, root) = connect()?;
    let window = active_window(&conn, root)?;
    let pid_prop = atom(&conn, NET_WM_PID)?;
    let pid = *property_u32s(&conn, window, pid_prop)?.first()?;
    if pid == 0 {
        return None;
    }
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let comm = comm.trim();
    (!comm.is_empty()).then(|| comm.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_x11_session_never_panics() {
        // Neste ambiente de CI não há servidor X; o importante é devolver `false`/`None`.
        assert!(!fullscreen_active());
        assert!(active_window_program().is_none());
    }
}

//! "Executar sempre como administrador" para o próprio Klyn, no escopo do usuário atual
//! (HKCU\\...\\AppCompatFlags\\Layers, o mesmo valor que a aba Compatibilidade do Windows grava).
//! Não exige administrador para ligar ou desligar e não mexe na máquina.

use crate::registry::{delete_value_hkcu, set_string_hkcu, Key, Root, View};

const LAYERS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
const FLAG: &str = "RUNASADMIN";

/// Tira o sinalizador de uma lista de opções ("~ RUNASADMIN WIN7RTM"); None se sobrar só o "~".
fn without_flag(value: &str) -> Option<String> {
    let rest: Vec<&str> = value
        .split_whitespace()
        .filter(|t| !t.eq_ignore_ascii_case(FLAG))
        .collect();
    (rest.iter().any(|t| *t != "~")).then(|| rest.join(" "))
}

fn with_flag(value: Option<&str>) -> String {
    let mut tokens: Vec<&str> = value.unwrap_or("~").split_whitespace().collect();
    if !tokens.iter().any(|t| t.eq_ignore_ascii_case(FLAG)) {
        tokens.push(FLAG);
    }
    if tokens.first() != Some(&"~") {
        tokens.insert(0, "~");
    }
    tokens.join(" ")
}

fn current(exe: &str) -> Option<String> {
    Key::open(Root::CurrentUser, LAYERS, View::Default)?.string(exe)
}

/// O Windows já abre este executável como administrador para o usuário atual?
pub fn run_as_admin_enabled(exe: &str) -> bool {
    current(exe).is_some_and(|v| v.split_whitespace().any(|t| t.eq_ignore_ascii_case(FLAG)))
}

/// Liga ou desliga. Preserva outras opções de compatibilidade que já existam no valor.
pub fn set_run_as_admin(exe: &str, enabled: bool) -> Result<(), String> {
    let existing = current(exe);
    if enabled {
        set_string_hkcu(LAYERS, exe, &with_flag(existing.as_deref()))
    } else {
        match existing.as_deref().and_then(without_flag) {
            Some(rest) => set_string_hkcu(LAYERS, exe, &rest),
            None => delete_value_hkcu(LAYERS, exe),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_is_added_and_removed_keeping_other_options() {
        assert_eq!(with_flag(None), "~ RUNASADMIN");
        assert_eq!(with_flag(Some("~ WIN7RTM")), "~ WIN7RTM RUNASADMIN");
        assert_eq!(with_flag(Some("~ RUNASADMIN")), "~ RUNASADMIN");
        assert_eq!(without_flag("~ RUNASADMIN"), None);
        assert_eq!(
            without_flag("~ WIN7RTM RUNASADMIN"),
            Some("~ WIN7RTM".into())
        );
    }
}

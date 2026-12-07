#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Cria, consulta e remove de verdade uma tarefa no Agendador de Tarefas do Windows, com nome de
//! teste, para provar que a definição que o Klyn gera é aceita pelo sistema.

use klyn_core::autoclean::{task_xml, Every};
use klyn_platform_windows::schedule::{exists_named, install_named, remove_named};

fn round_trip(name: &str, every: Every, bypass: bool) {
    let _ = remove_named(name);
    assert!(!exists_named(name));
    let xml = task_xml(r"C:\Windows\System32\notepad.exe", every, 13, bypass);
    install_named(name, &xml).unwrap_or_else(|e| panic!("{every:?} bypass={bypass}: {e}"));
    assert!(
        exists_named(name),
        "a tarefa criada não aparece na consulta"
    );
    // Recriar por cima (F) também funciona.
    install_named(name, &xml).unwrap();
    remove_named(name).unwrap();
    assert!(!exists_named(name));
    // Remover o que não existe não é erro.
    remove_named(name).unwrap();
}

#[test]
fn the_scheduler_accepts_every_schedule_the_app_can_create() {
    for every in [Every::Daily, Every::Weekly, Every::Monthly] {
        round_trip(&format!(r"KlynTeste\auto-{}", every.code()), every, false);
    }
    round_trip(r"KlynTeste\auto-bypass", Every::Weekly, true);
}

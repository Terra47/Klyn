//! Teste de ponta a ponta da limpeza com quarentena, em disco de verdade, numa árvore de exemplo.
//! Só roda no Windows: os caminhos precisam ter letra de unidade (a política é do Windows).
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use klyn_core::policy::{Policy, PolicyContext};
use klyn_platform_windows::DiskQuarantine;
use klyn_services::cleanup::{plan_cleanup, purge, quarantine_plan, restore, QuarantineLedger};
use klyn_services::PlanIds;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

struct MemLedger {
    next: Mutex<i64>,
    stored: Mutex<Vec<(i64, String, String)>>,
}
impl QuarantineLedger for MemLedger {
    fn reserve(&self, _: &str, _: &str, _: i64) -> Result<i64, String> {
        let mut n = self.next.lock().unwrap();
        *n += 1;
        Ok(*n)
    }
    fn finish(&self, id: i64, stored: &str, _: bool, _: u64) -> Result<(), String> {
        self.stored
            .lock()
            .unwrap()
            .push((id, stored.to_owned(), String::new()));
        Ok(())
    }
    fn discard(&self, _: i64) {}
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn only_selected_items_of_the_category_move_and_everything_else_stays() {
    let tmp = tempfile::tempdir().unwrap();
    // O diretório temporário do CI usa nome curto (RUNNER~1), que a política recusa de
    // propósito; o caminho canônico traz o nome longo.
    let root = fs::canonicalize(tmp.path()).unwrap();
    let temp = root.join("fake_temp");
    let docs = root.join("fake_docs");
    let qdir = root.join("quarantine");
    fs::create_dir_all(temp.join("sub")).unwrap();
    fs::create_dir_all(&docs).unwrap();
    fs::write(temp.join("a.tmp"), vec![1u8; 10]).unwrap();
    fs::write(temp.join("keep.tmp"), vec![1u8; 10]).unwrap();
    fs::write(temp.join("sub").join("b.tmp"), vec![1u8; 20]).unwrap();
    fs::write(docs.join("tese.docx"), b"importante").unwrap();

    let temp_s = s(&temp);
    let env = move |name: &str| (name == "TEMP").then(|| temp_s.clone());
    let user = std::env::var("USERNAME").unwrap_or_default();
    let policy = Policy::new(PolicyContext {
        current_user: user,
        own_pid: std::process::id(),
    });
    let ids = PlanIds::default();

    // Fora da categoria: recusado antes de qualquer plano.
    assert!(plan_cleanup(&ids, "user_temp", &[s(&docs.join("tese.docx"))], &env).is_err());
    assert!(plan_cleanup(
        &ids,
        "user_temp",
        &[s(&temp.join("sub").join("b.tmp"))],
        &env
    )
    .is_err());
    assert!(docs.join("tese.docx").exists());

    // Dentro da categoria: move só o que foi marcado.
    let items = [s(&temp.join("a.tmp")), s(&temp.join("sub"))];
    let plan = plan_cleanup(&ids, "user_temp", &items, &env).unwrap();
    let ledger = MemLedger {
        next: Mutex::new(0),
        stored: Mutex::new(Vec::new()),
    };
    let fsq = DiskQuarantine;
    let (_, result) =
        quarantine_plan(plan, "user_temp", &policy, &fsq, &ledger, &s(&qdir), 1).unwrap();
    assert!(result
        .items()
        .iter()
        .all(|i| i.status == klyn_core::plan::ItemStatus::Succeeded));
    assert!(!temp.join("a.tmp").exists());
    assert!(!temp.join("sub").exists());
    assert!(temp.join("keep.tmp").exists(), "o que não foi marcado fica");
    assert!(
        docs.join("tese.docx").exists(),
        "fora da categoria nada é tocado"
    );

    // Restaura a pasta, sem sobrescrever.
    let stored = ledger.stored.lock().unwrap().clone();
    let sub_stored = &stored
        .iter()
        .find(|(_, p, _)| p.ends_with("\\sub"))
        .unwrap()
        .1;
    restore(&fsq, &policy, sub_stored, &s(&temp.join("sub"))).unwrap();
    assert!(temp.join("sub").join("b.tmp").exists());
    assert!(restore(&fsq, &policy, sub_stored, &s(&temp.join("sub"))).is_err());

    // Fim do prazo: apaga só dentro da quarentena.
    let a_stored = &stored
        .iter()
        .find(|(_, p, _)| p.ends_with("a.tmp"))
        .unwrap()
        .1;
    purge(&fsq, &s(&qdir), a_stored).unwrap();
    assert!(!Path::new(a_stored).exists());
    assert!(purge(&fsq, &s(&qdir), &s(&docs.join("tese.docx"))).is_err());
    assert!(docs.join("tese.docx").exists());
}

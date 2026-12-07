//! Testes de ataque da exclusão segura. Rodam só no Windows (runner do CI).
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use klyn_core::plan::{FailureKind, ItemStatus};
use klyn_core::policy::{Policy, PolicyContext};
use klyn_platform_windows::{delete_path_safely, end_process_safely};
use std::path::{Path, PathBuf};
use std::process::Command;

fn policy() -> Policy {
    Policy::new(PolicyContext {
        current_user: std::env::var("USERNAME").unwrap_or_else(|_| "runneradmin".into()),
        own_pid: std::process::id(),
    })
}

/// TEMP resolvido para o nome completo e sem o prefixo `\\?\` (a política recusa nomes 8.3).
fn temp_root(tag: &str) -> PathBuf {
    let canon = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let plain = PathBuf::from(canon.to_string_lossy().trim_start_matches(r"\\?\"));
    let dir = plain.join(format!("klyn-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Pasta "protegida" para servir de alvo do ataque: ProgramData é recusada pela política.
fn canary_dir(tag: &str) -> PathBuf {
    let base = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
    let dir = Path::new(&base).join(format!("klyn-canary-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("canary.txt"), b"nao apague").unwrap();
    dir
}

fn junction(link: &Path, target: &Path) {
    let ok = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "mklink /J falhou");
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn deletes_a_normal_file_and_folder_tree() {
    let root = temp_root("normal");
    let tree = root.join("pasta");
    std::fs::create_dir_all(tree.join("fundo")).unwrap();
    std::fs::write(tree.join("fundo").join("a.tmp"), b"x").unwrap();
    std::fs::write(tree.join("b.tmp"), b"y").unwrap();

    assert_eq!(
        delete_path_safely(s(&tree), &policy()),
        ItemStatus::Succeeded
    );
    assert!(!tree.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn junction_swapped_after_approval_is_not_followed() {
    let root = temp_root("swap");
    let canary = canary_dir("swap");

    // O plano foi aprovado para root\sub\canary.txt (caminho "seguro" dentro do TEMP)...
    let sub = root.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("canary.txt"), b"inocente").unwrap();
    let approved_path = sub.join("canary.txt");

    // ...mas, antes da execução, `sub` é trocada por uma junction para a pasta protegida.
    std::fs::remove_dir_all(&sub).unwrap();
    junction(&sub, &canary);

    let status = delete_path_safely(s(&approved_path), &policy());
    assert!(
        matches!(
            status,
            ItemStatus::Failed {
                kind: FailureKind::TargetChanged,
                ..
            }
        ),
        "esperava TargetChanged, veio {status:?}"
    );
    assert!(
        canary.join("canary.txt").exists(),
        "o alvo protegido foi tocado!"
    );

    let _ = Command::new("cmd").args(["/C", "rmdir"]).arg(&sub).output();
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&canary);
}

#[test]
fn deleting_a_junction_removes_only_the_link() {
    let root = temp_root("link");
    let canary = canary_dir("link");
    let link = root.join("atalho");
    junction(&link, &canary);

    let status = delete_path_safely(s(&link), &policy());
    assert_eq!(status, ItemStatus::Succeeded, "{status:?}");
    assert!(!link.exists(), "a junction deveria ter sumido");
    assert!(
        canary.join("canary.txt").exists(),
        "o destino da junction foi apagado!"
    );

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&canary);
}

#[test]
fn junction_inside_a_deleted_folder_is_not_traversed() {
    let root = temp_root("inside");
    let canary = canary_dir("inside");
    let tree = root.join("pasta");
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::write(tree.join("a.tmp"), b"x").unwrap();
    junction(&tree.join("para-fora"), &canary);

    let status = delete_path_safely(s(&tree), &policy());
    assert_eq!(status, ItemStatus::Succeeded, "{status:?}");
    assert!(!tree.exists());
    assert!(
        canary.join("canary.txt").exists(),
        "a recursão atravessou a junction!"
    );

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&canary);
}

#[test]
fn protected_locations_are_refused() {
    let windir = std::env::var("windir").unwrap_or_else(|_| r"C:\Windows".into());
    for p in [
        format!(r"{windir}\System32\drivers\etc\hosts"),
        r"C:\Windows\System32".to_string(),
        r"C:\Program Files".to_string(),
    ] {
        let status = delete_path_safely(&p, &policy());
        assert!(
            matches!(
                status,
                ItemStatus::Failed {
                    kind: FailureKind::PolicyDenied,
                    ..
                }
            ),
            "{p}: {status:?}"
        );
    }
}

/// Uma cópia do ping.exe fora da pasta do Windows (o original é protegido pela política e nunca
/// seria encerrado). A cópia roda de uma pasta temporária, como um programa comum do usuário.
fn spawn_sleeper() -> std::process::Child {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "klyn-sleeper-{}-{}",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let exe = dir.join("ping.exe");
    std::fs::copy(format!(r"{windir}\System32\PING.EXE"), &exe).unwrap();
    Command::new(exe)
        .args(["-n", "120", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn ends_a_normal_process_after_revalidation() {
    let mut child = spawn_sleeper();
    let status = end_process_safely(child.id(), "PING.EXE", &policy());
    assert_eq!(status, ItemStatus::Succeeded);
    assert!(child.wait().is_ok());
}

#[test]
fn pid_reused_by_another_executable_is_not_ended() {
    let mut child = spawn_sleeper();
    // O usuário viu "notepad.exe" com este PID, mas o PID agora é de outro executável.
    let status = end_process_safely(child.id(), "notepad.exe", &policy());
    assert!(matches!(
        status,
        ItemStatus::Failed {
            kind: FailureKind::TargetChanged,
            ..
        }
    ));
    assert!(
        child.try_wait().unwrap().is_none(),
        "o processo seguiu vivo"
    );
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn own_and_critical_processes_are_refused_by_policy() {
    for (pid, name) in [
        (std::process::id(), "qualquer.exe"),
        (0, "System Idle Process"),
        (4, "System"),
    ] {
        let status = end_process_safely(pid, name, &policy());
        assert!(
            matches!(
                status,
                ItemStatus::Failed {
                    kind: FailureKind::PolicyDenied,
                    ..
                }
            ),
            "pid {pid} deveria ser recusado: {status:?}"
        );
    }
}

#[test]
fn missing_process_is_reported_not_found() {
    // PID alto e improvável de existir.
    let status = end_process_safely(4_000_000_000, "ghost.exe", &policy());
    assert!(matches!(status, ItemStatus::Failed { .. }));
}

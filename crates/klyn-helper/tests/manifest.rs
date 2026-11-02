//! O binário do helper precisa carregar o manifesto `requireAdministrator` (UAC por operação).
#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[test]
fn helper_embeds_require_administrator_manifest() {
    let exe = std::fs::read(env!("CARGO_BIN_EXE_klyn-helper")).unwrap();
    let needle = b"requireAdministrator";
    assert!(
        exe.windows(needle.len()).any(|w| w == needle),
        "manifesto requireAdministrator não encontrado no klyn-helper.exe"
    );
}

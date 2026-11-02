//! Embute o manifesto `requireAdministrator` (UAC por operação). Só no alvo MSVC.

fn main() {
    println!("cargo:rerun-if-changed=klyn-helper.manifest");
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "windows" && target_env == "msvc" {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        // Sem isto o linker gera o próprio trecho de UAC (asInvoker) e conflita com o nosso.
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\klyn-helper.manifest");
    }
}

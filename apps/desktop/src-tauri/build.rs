fn main() {
    // Manifesto explícito: o app principal roda sempre como o usuário (asInvoker).
    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows-app.manifest"));
    let attrs = tauri_build::Attributes::new().windows_attributes(windows);
    if let Err(e) = tauri_build::try_build(attrs) {
        // build.rs não pode devolver erro; falha o build com a mensagem.
        eprintln!("tauri-build falhou: {e}");
        std::process::exit(1);
    }
}

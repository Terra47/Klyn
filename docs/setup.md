# Ambiente de desenvolvimento

Requisitos para compilar o Klyn no Windows 10 22H2 ou Windows 11 (x64). Versões exatas ficam em `rust-toolchain.toml` e em `package.json`.

1. **Visual Studio Build Tools** com a carga de trabalho "Desenvolvimento para desktop com C++" (compilador MSVC e Windows SDK).
2. **Rust** via [rustup](https://rustup.rs). Ao entrar na pasta do projeto, o `rustup` instala sozinho a versão fixada em `rust-toolchain.toml` (inclui `clippy` e `rustfmt`).
3. **Node.js** 22 (LTS) e **pnpm** 10.
4. **WebView2 Runtime**: já vem no Windows 11. No Windows 10, o instalador do Klyn baixa o runtime se faltar; para desenvolver, instale o [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Comandos

```
pnpm install
pnpm --filter @klyn/desktop tauri dev      # abre o app em modo desenvolvimento
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --exclude klyn-desktop   # no Windows (ver docs/known-issues.md)
pnpm --filter @klyn/desktop lint
pnpm --filter @klyn/desktop test
python3 scripts/check_architecture.py
```

Os tipos TypeScript em `apps/desktop/src/bindings.ts` são gerados pelo teste `export_typescript_bindings` do `klyn-desktop` (rode `cargo test -p klyn-desktop` no Linux ou no macOS) e conferidos pelo CI.

## Linux (CI e desenvolvimento do núcleo)

Instale as bibliotecas do Tauri (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libjavascriptcoregtk-4.1-dev`, `librsvg2-dev`, `libayatana-appindicator3-dev`, `libssl-dev`).

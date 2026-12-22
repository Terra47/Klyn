# Flatpak do Klyn

Pacote Flatpak publicado pelo próprio projeto, no Release do GitHub.

- Instalar: `flatpak install --user Klyn-linux-x86_64.flatpak` e abrir com `flatpak run io.github.Terra47.Klyn`.
- Compilar à mão: `packaging/flatpak/build-local.sh`.
- Depois de mudar `Cargo.lock` ou `pnpm-lock.yaml`: `packaging/flatpak/gerar-fontes.sh`.

O build não usa rede. As dependências vêm de `cargo-sources.json` e `node-sources.json`.

Limites do sandbox: o Klyn só enxerga os processos de dentro dele, não há operações de administrador
(o helper com polkit não existe aqui), nem serviços, autostart ou pacotes do sistema.
O acesso é à pasta pessoal (`--filesystem=home`) porque a análise e a limpeza de armazenamento precisam dela.

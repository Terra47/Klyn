# Contribuindo com o Klyn

O Klyn é source-available (PolyForm Noncommercial 1.0.0), gratuito e mantido por uma pessoa. O projeto segue o plano e as regras do [KLYN_GUIDE.md](../docs/KLYN_GUIDE.md), e contribuições são avaliadas contra elas.

## Antes de começar

1. Leia o guia, em especial as regras de segurança e a arquitetura (`klyn-core` não depende de SO nem de Tauri).
2. Abra uma issue descrevendo a mudança antes de um PR grande. Mudanças de arquitetura, dependências ou escopo precisam ser combinadas antes do PR.
3. Aceite o [CLA](../docs/CLA.md): ao abrir um PR você declara concordar com ele.

## Regras de código

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_architecture.py
pnpm --filter @klyn/desktop typecheck lint test
```

- Sem `unwrap`/`expect` fora de testes; `unsafe` só com comentário `SAFETY`.
- Não são aceitas métricas inventadas, "limpeza de RAM" nem operação destrutiva sem prévia e confirmação.
- Dependências novas precisam ter licença permitida (`cargo deny check`).

## Marca

Contribuições não dão direito ao nome nem ao logotipo. Veja [TRADEMARKS.md](../docs/TRADEMARKS.md).

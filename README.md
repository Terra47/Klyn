# Klyn

Aplicativo desktop de gerenciamento, manutenção e monitoramento de computadores, com foco em transparência, segurança e processamento local. Windows 10 22H2 e Windows 11 primeiro; Linux depois.

> **Status:** em desenvolvimento (Fase 1). Ainda não há versão utilizável.

## Licença

O código é **source-available**, sob a [PolyForm Noncommercial License 1.0.0](LICENSE). **Não é software open source** no sentido da OSI: o uso comercial não é permitido sem autorização. O nome e a marca **Klyn** são protegidos separadamente (veja [TRADEMARKS.md](TRADEMARKS.md)).

## Instalação e aviso do Windows

O Klyn é gratuito e **não usa certificado de assinatura de código**. Por isso, o instalador pode mostrar o aviso "O Windows protegeu seu computador" (SmartScreen). Isso é esperado para software não assinado; confira sempre a origem do download antes de continuar.

## Contribuir e segurança

[CONTRIBUTING.md](CONTRIBUTING.md) · [CLA.md](CLA.md) · [SECURITY.md](SECURITY.md)

## Desenvolvimento

O documento que guia todo o projeto é o [KLYN_MASTER_GUIDE.md](KLYN_MASTER_GUIDE.md): decisões, arquitetura, regras de segurança e checklist de cada fase.

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_architecture.py
```

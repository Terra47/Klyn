# Problemas conhecidos

| Data | Área | Descrição | Estado |
| --- | --- | --- | --- |
| 2026-11-01 | store | `rusqlite_migration` 2.6 exige `rusqlite` 0.40; fixado em 0.40 em vez do 0.41 | Aberto: reavaliar quando houver versão compatível |
| 2026-11-01 | CPU Windows | Leitura via PDH validada só pelo CI (runner Windows) e por compilação cruzada; ainda não conferida contra o Gerenciador de Tarefas na máquina do Terra | Aberto até teste manual no Windows 10 |
| 2026-11-01 | app | `tauri-specta` e `specta` estão em release candidate (`=2.0.0-rc.26`), fixados com `=` como a documentação do crate exige; o crate `tauri` mais recente é 3.0.0-alpha, e o Klyn segue o Tauri 2 (D1) | Aberto: reavaliar quando saírem versões estáveis |
| 2026-11-01 | app | Ícone é um placeholder gerado, não a identidade do Klyn | Aberto até a Fase 2 (logotipo) |
| 2026-11-01 | app | Textos em pt-BR fixos em `src/strings.ts`; i18n e inglês entram na Fase 2 | Aberto até a Fase 2 |
| 2026-11-01 | app | O app Tauri ainda não foi executado numa janela real (só compilado, testado e empacotado o frontend); no Linux/CI a leitura de CPU retorna "não suportado" por design | Aberto até teste manual no Windows 10 |
| 2026-11-01 | CI | No Windows, o executável de teste do `klyn-desktop` não carrega (`0xc0000139`, `STATUS_ENTRYPOINT_NOT_FOUND`): o manifesto do Common Controls v6 só é embutido no binário, não nos testes. No CI Windows o shell é compilado e analisado pelo clippy, mas seus testes rodam só no Linux | Aberto: investigar embutir o manifesto nos testes |

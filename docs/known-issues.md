# Problemas conhecidos

| Data | Área | Descrição | Estado |
| --- | --- | --- | --- |
| 2026-11-01 | store | `rusqlite_migration` 2.6 exige `rusqlite` 0.40; fixado em 0.40 em vez do 0.41 | Aberto: reavaliar quando houver versão compatível |
| 2026-11-01 | CPU Windows | Leitura via PDH validada só pelo CI (runner Windows) e por compilação cruzada; ainda não conferida contra o Gerenciador de Tarefas na máquina de Terra47 | Resolvido em 2026-11-01: Terra47 confirmou que bate com o Gerenciador de Tarefas |
| 2026-11-01 | app | `tauri-specta` e `specta` estão em release candidate (`=2.0.0-rc.26`), fixados com `=` como a documentação do crate exige; o crate `tauri` mais recente é 3.0.0-alpha, e o Klyn segue o Tauri 2 (D1) | Aberto: reavaliar quando saírem versões estáveis |
| 2026-11-01 | app | Ícone é um placeholder gerado, não a identidade do Klyn | Resolvido na Fase 2: ícones gerados do "K" (`packages/brand/klyn-mark.svg`) |
| 2026-11-01 | app | Textos em pt-BR fixos em `src/strings.ts` | Resolvido na Fase 2: i18next com pt-BR e en |
| 2026-11-01 | app | O app Tauri ainda não foi executado numa janela real (só compilado, testado e empacotado o frontend); no Linux/CI a leitura de CPU retorna "não suportado" por design | Resolvido: Terra47 executou no Windows 10; a Fase 2 também foi executada sob Xvfb/WebKitGTK no Linux |
| 2026-11-01 | CI | No Windows, o executável de teste do `klyn-desktop` não carrega (`0xc0000139`, `STATUS_ENTRYPOINT_NOT_FOUND`): o manifesto do Common Controls v6 só é embutido no binário, não nos testes. No CI Windows o shell é compilado e analisado pelo clippy, mas seus testes rodam só no Linux | Aberto: investigar embutir o manifesto nos testes |
| 2026-11-01 | i18n | Mensagens de erro do núcleo Rust (ex.: "recurso não suportado nesta plataforma") vêm em pt-BR fixo e aparecem misturadas na UI em inglês | Aberto: trocar por códigos de erro traduzidos na UI (Fase 3) |
| 2026-11-01 | UI | Tema "Sistema" (padrão) segue o SO; sem preferência de SO o WebKitGTK cai no claro, apesar de a identidade ser escura | Aberto: **perguntar a Terra47** se o padrão deve ser sempre escuro |

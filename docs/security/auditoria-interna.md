# Revisão interna da Fase 11 (modo autônomo, 2026-12-07)

Esta é uma **revisão interna feita por mim (Claude), não uma auditoria externa**. Ela não substitui o Portão 3 (auditoria independente), que exige contratar uma pessoa ou empresa e é decisão da Terra.

## O que foi verificado e o resultado

| Item | Resultado |
|---|---|
| Blocos `unsafe` em Rust | 124 ocorrências, **todas com comentário `SAFETY`** explicando por que são seguras (varredura de todos os `.rs` do projeto). Nenhuma fora de `klyn-platform-windows`, `klyn-helper` e `klyn-core/path.rs`. |
| Privacidade / rede | O código do Klyn **não faz nenhuma conexão de rede**: nenhum uso de HTTP no TypeScript e nenhum cliente HTTP nas dependências diretas. O `reqwest` aparece só dentro do próprio Tauri. A política de segurança do WebView (CSP) restringe `connect-src` a `'self'` e IPC local, então a interface não consegue falar com a internet. Sem telemetria. |
| Permissões do Tauri | Apenas `core:default` (sem acesso ao sistema de arquivos, shell ou HTTP pela interface). |
| Programas externos executados | Um só: `wevtutil.exe` (System32, caminho montado de `%SystemRoot%`, argumentos fixos, sem shell, sem janela, tempo limite de 20 s, saída limitada a 8 MB). Desinstaladores de apps rodam o `UninstallString` do próprio programa, só com confirmação reforçada. |
| Robustez de leitores | Testes com entradas aleatórias determinísticas (milhares de casos) para o leitor de XML do Log de Eventos e para o tratamento de linhas de comando: **nenhum pânico**. |
| Licenças | 431 pacotes de terceiros, lista em `licencas-dependencias.md`. Nenhuma GPL/AGPL. 5 pacotes MPL-2.0 (cssparser, selectors e afins, vindos do Tauri; copyleft por arquivo, usados sem modificação). `r-efi` aceita MIT ou Apache (a opção LGPL é alternativa). A fonte Geist é OFL. Dependências npm de produção (16 pacotes) conferidas: MIT, ISC, Apache-2.0 OR MIT e OFL-1.1. O `cargo-deny` continua rodando no CI. |
| Vulnerabilidades conhecidas | `cargo-deny` no CI; hoje verde após atualizar `serde_json` (RUSTSEC-2026-0649/0650). |

## O que NÃO foi feito (precisa de pessoas ou da Terra)
- Auditoria de segurança externa (orçamento, contratação).
- Testes de carga com discos muito grandes e muitos processos: precisam de Windows real.
- Revisão de acessibilidade com leitor de tela e teclado: precisa de teste manual no Windows.
- Perfil de consumo no Windows já é medido no CI (Rust: ~0,07% CPU / ~36 MB); não houve nova otimização porque está bem abaixo do orçamento (1% / 150 MB).

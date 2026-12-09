# Modelo de ameaças do Klyn (Fase 3)

Versão 0.1 · rascunho · escopo: Windows (o Linux terá o seu na Fase 10).

## 1. O que protegemos

| Ativo | Por que importa |
| --- | --- |
| Arquivos do usuário e do sistema | Uma exclusão errada pode quebrar o Windows ou apagar dados pessoais |
| Serviços e processos essenciais | Desativar ou encerrar o errado derruba a máquina |
| Privilégio de administrador | É o que um atacante local mais quer obter |
| Diário de operações | É a prova do que o Klyn fez |

## 2. Fronteiras de confiança

```
UI (WebView)  ->  shell Tauri (usuário comum, asInvoker)  ->  klyn-helper (administrador, UAC por operação)
   não confiável        confiável, sem privilégio               confiável, privilegiado, curto
```

- A UI **não é** confiável: tudo que ela pede passa por plano, revisão e aprovação no núcleo.
- O shell roda sem privilégio e **nunca** executa mudanças que exijam administrador.
- O `klyn-helper` só existe durante uma operação aprovada e encerra ao terminar.

## 3. Atacantes considerados

1. **Processo malicioso do mesmo usuário** (sem privilégio), tentando usar o Klyn para ganhar administrador.
2. **Outro usuário da mesma máquina**, tentando falar com o helper ou ler o diário.
3. **Erro do próprio Klyn** (bug, lista incompleta), que seria um "atacante acidental".

Fora de escopo: administrador/SYSTEM já comprometido (já pode fazer tudo), malware que altera o instalador antes da instalação, ataques físicos.

## 4. Ameaças e mitigações

| # | Ameaça | Mitigação | Verificação |
| --- | --- | --- | --- |
| T1 | Plano pede para apagar caminho protegido (System32, Program Files, perfil de outro usuário) | Política central no núcleo; helper revalida **cada item** com a mesma política; negado bloqueia o plano inteiro | Testes negativos em `klyn-core::policy` |
| T2 | Caminho disfarçado (`..`, nome curto 8.3, ADS, UNC, `\\.\`) | `NormalizedPath` rejeita o que não consegue provar seguro | Testes em `klyn-core::path` |
| T3 | **TOCTOU**: junction/symlink trocado entre a aprovação e a execução, fazendo um caminho "seguro" apontar para System32 | Helper abre sem seguir pontos de reanálise, confirma o caminho final **pelo handle** e apaga **pelo handle** | Teste de ataque (junction trocada) |
| T4 | Symlink/junction dentro da pasta limpa apontando para fora | Scanner e helper tratam ponto de reanálise como item a remover, nunca como pasta a percorrer | Teste do scanner (já no CI Windows) |
| T5 | Outro processo conecta no named pipe do helper e injeta um plano | ACL do pipe restrita ao SID do usuário que iniciou; um único cliente | Teste de ataque (pipe de outro usuário) |
| T6 | Processo do mesmo usuário se passa pelo app e envia plano ao helper | O helper **não confia no plano**: revalida tudo; o pior caso é uma operação que o usuário já poderia fazer, limitada pela política. O UAC por operação torna a elevação visível | Revisão de design; limites de T1 |
| T7 | Substituição do `klyn-helper.exe` por um binário malicioso | Instalado em Program Files (só administradores escrevem); o app inicia o helper por caminho absoluto fixo ao lado do executável | Revisão do instalador |
| T8 | Mensagem malformada ou gigante derruba/engana o helper | Protocolo tipado e versionado, tamanho máximo de mensagem, versão desconhecida é recusada | Testes de protocolo |
| T9 | Operação genérica de execução (rodar comando, caminho arbitrário) | Não existe no enum de operações; só operações conhecidas | Revisão de tipos |
| T10 | Falha escondida (relatar sucesso quando falhou) | `PlanResult` item a item; sucesso só se todos tiveram sucesso; parcial é parcial | Testes em `klyn-core::plan` |
| T11 | Adulteração do diário | Gatilhos recusam UPDATE/DELETE. **Limite conhecido:** quem escreve no arquivo do banco pode recriá-lo; o diário protege contra erro do app, não contra o dono da conta | Testes em `klyn-store` |
| T12 | Elevação silenciosa | UAC por operação; sem serviço permanente; app principal `asInvoker` | Manifestos |
| T13 | Lista de proteção incompleta | Listas em rascunho (**revisão de Terra47 pendente**); serviços desconhecidos exigem confirmação reforçada | Revisão humana |

## 5. Riscos aceitos (por enquanto)

- Sem assinatura de código (D13): o Windows mostra aviso do SmartScreen e não há verificação de editor do binário. Mitiga-se com instalação em Program Files e distribuição só pelo repositório oficial.
- Um processo do mesmo usuário pode **pedir** uma operação ao helper (T6). O limite é a política e o UAC visível.
- O arquivo do banco do diário pertence ao usuário (T11).

## 6. Revisão de `unsafe`

Todo bloco `unsafe` leva comentário `SAFETY`. O lint `unsafe_op_in_unsafe_fn` está em `deny`, assim como `unwrap`/`expect`. A revisão bloco a bloco ficará em `docs/security/unsafe-review.md` ao final da Fase 3.

## 7. Pendências

- Formato de IPC (decisão de dependência aguardando Terra47).
- Testes de ataque T3 e T5 só rodam no CI Windows.
- Revisar listas de T1/T13 com Terra47.

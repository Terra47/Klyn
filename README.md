<p align="center">
  <img src="docs/images/hero.svg" alt="Klyn. Entenda o seu PC. Só mude o que você aprovar." width="100%">
</p>

<p align="center">
  <a href="https://github.com/Terra47/Klyn/releases/download/v0.10.2/Klyn_0.10.2_x64-setup.exe"><img src="docs/images/baixar.svg" alt="Baixar o Klyn 0.10.2 para Windows" width="300"></a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licença: PolyForm Noncommercial 1.0.0" src="https://img.shields.io/badge/licen%C3%A7a-PolyForm%20Noncommercial-444444"></a>
  <a href="https://github.com/Terra47/Klyn/releases/latest"><img alt="Última versão" src="https://img.shields.io/github/v/release/Terra47/Klyn?color=444444"></a>
  <img alt="Windows 10 e 11" src="https://img.shields.io/badge/Windows-10%20%C2%B7%2011-444444">
  <img alt="Linux: planejado" src="https://img.shields.io/badge/Linux-planejado-444444">
  <img alt="Sem telemetria" src="https://img.shields.io/badge/telemetria-nenhuma-444444">
</p>

<p align="center">
  Português · <a href="README.en.md">English</a>
</p>

# Klyn

O Klyn é um monitor e mantenedor de sistema para Windows 10 e 11. Mostra CPU, memória, GPU e disco em tempo real, lista o que ocupa espaço e o que inicia com o Windows, e faz limpezas depois de mostrar o que será alterado.

É gratuito, roda localmente e não exige conta. O código-fonte pode ser lido neste repositório.

[Baixar](#instalação) · [Capturas](#o-klyn-por-dentro) · [O que ele faz](#o-que-ele-faz) · [Como ele trabalha](#como-ele-trabalha) · [Segurança](#segurança-e-privacidade) · [Roadmap](#roadmap) · [FAQ](#perguntas-frequentes) · [Licença](#licença-e-créditos)

## Por que existe

Programas de limpeza costumam prometer "liberar RAM", omitir a origem dos números e apagar arquivos sem mostrar a lista. O Klyn faz o inverso: cada valor vem de uma API do Windows e a tela informa qual. Quando uma leitura não existe no PC, aparece "indisponível" com o motivo, nunca um valor estimado.

| Princípio | Como funciona |
|---|---|
| Leitura direta | Lê contadores PDH, WMI e APIs do Windows, os mesmos que o Gerenciador de Tarefas usa, e mostra a fonte de cada valor. |
| Prévia obrigatória | Apagar, desinstalar ou desativar um item mostra antes a lista exata do que muda. |
| Quarentena | A limpeza move os arquivos para uma pasta restaurável. Exclusão permanente é uma opção desligada por padrão. |
| Memória | Não há botão de "limpar RAM". A tela de memória lista programas que podem ser fechados, e o Klyn só encerra um depois da sua confirmação. |
| Sem driver | Não instala nem carrega driver de kernel. Sem sensor disponível, a temperatura aparece como indisponível. |
| Local | Sem conta, sem telemetria, sem envio de dados. |

## O Klyn por dentro

As capturas abaixo usam dados de demonstração, feitos para este README. Os números não são medições de um computador real.

### Painel

O disco do logo mostra CPU, memória, GPU e disco ao mesmo tempo, cada um no seu quarto, preenchido conforme o uso. Com tudo normal, a tela diz "Tudo em ordem." Quando uma regra de alerta é atingida, ela diz qual foi e qual era o limite.

<p align="center">
  <img src="docs/images/captura-painel.png" alt="Painel do Klyn: o disco do logo preenchido pelo uso de CPU, memória, GPU e disco, com a mensagem Tudo em ordem, tempo ligado, memória em uso e temperaturas." width="100%">
</p>

### Desempenho

Gráficos de CPU, memória e GPU, em tempo real (30 segundos) ou nos últimos 120 segundos, e a lista de processos com consumo de CPU e memória. Programas que passam do limite ficam marcados, e dá para encerrar um processo depois de uma confirmação. Processos protegidos do sistema não podem ser encerrados pelo Klyn.

<p align="center">
  <img src="docs/images/captura-desempenho.png" alt="Tela Desempenho: gráficos de CPU, memória e GPU e a lista de processos com botão Encerrar." width="100%">
</p>

### Memória

O anel mostra memória em uso, em cache e livre. Memória "em uso" alta é normal no Windows, porque ele usa a RAM livre como cache e a devolve quando um programa pede. O que conta é o commit (a memória que o sistema já prometeu aos programas) e a paginação, e é isso que a tela explica. Para liberar memória de verdade, há uma lista fechada de programas dispensáveis (por exemplo Xbox, Widgets e Phone Link) que só aparecem quando não têm janela aberta, com prévia e confirmação.

<p align="center">
  <img src="docs/images/captura-memoria.png" alt="Tela Memória: anel de uso com memória em uso, em cache e livre, e a barra de commit." width="100%">
</p>

### Inicialização

Tudo o que abre junto com o Windows, com a origem (registro, pasta, Agendador de Tarefas), o fabricante, a assinatura e o que cada item consome hoje. Você liga e desliga cada um. Os serviços ficam na mesma tela e o Klyn guarda a configuração anterior de cada serviço que você muda, para restaurar.

<p align="center">
  <img src="docs/images/captura-inicializacao.png" alt="Tela Inicialização: lista de programas que abrem com o Windows, com fabricante, origem, consumo e chave para ligar ou desligar." width="100%">
</p>

### Aplicativos

Os programas instalados, tradicionais e da Microsoft Store, com tamanho, versão e editor. A desinstalação usa o desinstalador do próprio programa. Depois, o Klyn sugere restos para limpar (pastas e registros) e só mostra a lista, sem apagar sozinho. Existe uma lista de itens protegidos que ele se recusa a desinstalar.

<p align="center">
  <img src="docs/images/captura-aplicativos.png" alt="Tela Aplicativos: lista de programas instalados com versão, editor, tamanho e botão Desinstalar." width="100%">
</p>

### Armazenamento

Quatro abas: visão geral (ocupação de cada disco, evolução do uso e saúde dos discos), varredura, pesquisa de arquivos e limpeza. A limpeza mostra cada pasta e cada item antes de qualquer coisa, e o que sai vai para a quarentena. Arquivos pouco usados podem ser movidos para outro disco, com conferência por SHA-256 antes de apagar o original.

<p align="center">
  <img src="docs/images/captura-armazenamento.png" alt="Tela Armazenamento: ocupação dos discos C e D, evolução do uso com previsão de quando enche e saúde dos discos." width="100%">
</p>

### Ferramentas

Diagnósticos que só rodam quando você pede: resumo do gargalo (o que mais limita o PC agora), equipamento (processador, placa de vídeo, pentes e slots de memória, discos, placa-mãe), bateria, eventos críticos do Windows com orientação, guia de reparo (SFC e DISM) e relatório do sistema, sem dados pessoais, que dá para comparar com outro.

<p align="center">
  <img src="docs/images/captura-ferramentas.png" alt="Tela Ferramentas: resumo de gargalo e descrição do equipamento (sistema, processador, placa de vídeo, memória e discos)." width="100%">
</p>

## O que ele faz

| Área | Recursos |
|---|---|
| Monitoramento | CPU, memória, GPU e disco ao vivo; gráficos de 30 e 120 segundos; processos por CPU e memória, com filtros e menu por processo; tempo ligado; atividade recente do próprio Klyn. |
| Memória | Cache, commit, paginação e compressão; avaliação de pressão com a regra e o limite à vista; liberar memória por lista revisada; encerrar processo pesado com confirmação. |
| Armazenamento | Visão geral por disco; varredura rápida, completa, por disco ou por pasta; arquivos duplicados por conteúdo (SHA-256); pesquisa de arquivos; limpeza com prévia; quarentena com restauração e prazo configurável; previsão de quando o disco enche; mover arquivos pouco usados para outro disco com conferência por SHA-256; aviso no canto e notificação do Windows quando uma varredura longa termina; limpeza automática opcional. |
| Saúde dos discos | Estado de cada disco como o Windows informa, com atributos SMART quando o disco os fornece (a tabela completa exige administrador). |
| Inicialização e serviços | Itens de inicialização com impacto medido e assinatura; ligar e desligar; serviços com configuração anterior guardada; ponto de restauração opcional antes de mudar serviços; filtros, selo "Requer administrador", desfazer mudanças e agrupamento de serviços por sessão; itens pesados destacados e "Arranque limpo" com resumo do antes e depois. |
| Aplicativos | Lista unificada, ordenada por tamanho; selos (Store, driver, Xbox); agrupamento por família; filtro de antigos e pouco usados; copiar caminho e abrir pasta; desinstalar pelo desinstalador do programa ou pelo sistema (Store); sugestão de restos depois. |
| Ferramentas | Hardware (inclui pentes de memória, slots e velocidade), bateria, eventos críticos do Windows com ordenação, filtros e orientação, guia de reparo (SFC e DISM), relatório do sistema sem dados pessoais com resumo, comparador entre dois relatórios e resumo de gargalo (o que mais limita o PC agora). |
| Temperatura | CPU e GPU quando há fonte (NVIDIA, HWiNFO, Core Temp, LibreHardwareMonitor e outras); zona térmica do Windows como aproximação. Sem fonte, indisponível e um guia para ativar. |
| Preferências | Tema claro ou escuro, português e inglês, animação de abertura, modo administrador, segundo plano na bandeja, backup e restauração das preferências. |

## Como ele trabalha

<p align="center">
  <img src="docs/images/fluxo.svg" alt="Cinco passos: medir, explicar, prévia, confirmar, desfazer." width="100%">
</p>

1. Medir: lê o que o Windows informa e mostra a origem de cada número.
2. Explicar: cada tela diz o que o valor significa e quando ele passa a ser um problema.
3. Prévia: antes de apagar, desinstalar ou desativar, lista o que vai mudar.
4. Confirmar: a decisão é sua. O Klyn pede administrador (UAC) só para a ação que exige.
5. Desfazer: a limpeza vai para a quarentena e pode ser restaurada dentro do prazo.

### O que ele recusa fazer

- Limpar pastas do sistema ou os seus documentos pessoais, ou encerrar processos e serviços críticos. Existe uma lista de itens protegidos.
- Apagar sem prévia.
- Instalar ou carregar driver de kernel.
- Baixar nada sozinho. Para ativar sensores, ele só abre a página oficial do programa no seu navegador, quando você clica.

## Instalação

Você precisa de Windows 10 (22H2) ou Windows 11.

1. [Baixe o instalador](https://github.com/Terra47/Klyn/releases/download/v0.10.2/Klyn_0.10.2_x64-setup.exe) (`Klyn_0.10.2_x64-setup.exe`). Se já tinha uma versão antiga, desinstale-a antes.
2. Abra o arquivo baixado.
3. Se aparecer **"O Windows protegeu o computador"**, clique em **Mais informações** e depois em **Executar assim mesmo**.
4. Siga o instalador. Ele pergunta se o Klyn deve abrir sempre como administrador. A resposta padrão é não, e dá para mudar depois em Configurações.

### Sobre o aviso do Windows

O Klyn é gratuito e não usa certificado de assinatura de código, que é pago e renovado todo ano. O SmartScreen desconfia de qualquer programa novo e sem assinatura, então mostra o aviso. Ele não quer dizer que o arquivo seja perigoso. Baixe só desta página e confira o arquivo se quiser.

### Conferir o arquivo (opcional)

Na mesma página de versões há o `SHA256SUMS.txt`. No PowerShell, na pasta do download:

```powershell
Get-FileHash .\Klyn_0.10.2_x64-setup.exe -Algorithm SHA256
```

O resultado deve ser igual ao do arquivo.

### Desinstalar

Em **Configurações do Windows → Aplicativos**, como qualquer programa. O desinstalador também remove a tarefa da limpeza automática, se você a tiver ligado.

## Segurança e privacidade

- Sem conta e sem telemetria. Nenhum dado sai do computador. A única conexão acontece quando você clica para abrir, no navegador, a página oficial de um programa de sensores.
- Itens protegidos: pastas do sistema, documentos pessoais, processos e serviços críticos não podem ser alterados pelo Klyn.
- Permissões mínimas: o app abre sem administrador. Um helper separado pede elevação (UAC) só para o que exige e mostra o que vai mudar.
- Sem driver de kernel.
- Diário de alterações: tudo que o Klyn muda é registrado e aparece em "Atividade recente". Se o diário não abrir, nenhuma alteração é feita.
- Falhas de segurança: veja [SECURITY.md](.github/SECURITY.md).

## Roadmap

| | Estado |
|---|---|
| Windows 10 22H2 e Windows 11 | Disponível (versão 0.10.2). Testado numa máquina real com Windows 10; mais testes no Windows 11 e em outros computadores estão em andamento. |
| Limpeza automática com o Klyn fechado | Disponível, desligada por padrão. Ainda precisa de mais testes em computadores diferentes. |
| Linux | Planejado, sem data. Hoje o código só lê CPU, memória e processos no Linux. |
| Assinatura de código | Não planejada. O projeto é gratuito e não usa certificado. |

## Perguntas frequentes

**É seguro?** O código pode ser lido e o Klyn bloqueia os itens críticos do sistema, mas é uma versão beta. Se for apagar algo importante, deixe a quarentena como destino, que é o padrão.

**Por que não limpa a RAM?** Porque não adianta. O Windows usa a memória livre como cache e a devolve quando um programa pede. Forçar a limpeza só faz o computador reler dados do disco. O Klyn oferece uma lista de programas que dá para fechar com segurança.

**Por que o Windows avisou na instalação?** Veja [Sobre o aviso do Windows](#sobre-o-aviso-do-windows).

**Por que a temperatura aparece como indisponível?** O Windows não entrega a temperatura da CPU sem um driver do fabricante, e o Klyn não usa driver de kernel. Se você tem o HWiNFO, o Core Temp ou o LibreHardwareMonitor aberto, ele lê dali. Em placas NVIDIA, lê pelo driver da placa. A tela explica como ativar.

**Funciona no Windows 11?** Foi feito para os dois, mas até agora só foi testado numa máquina real com Windows 10.

**E no Linux?** Está planejado, sem data. Ainda não existe versão.

**Posso usar na minha empresa?** A licença não permite uso comercial. Veja abaixo.

**Encontrei um erro. O que faço?** Abra uma [issue](https://github.com/Terra47/Klyn/issues) dizendo a versão, o que aconteceu e o que esperava. Para falhas de segurança, use o [SECURITY.md](.github/SECURITY.md).

## Desenvolvimento

O Klyn é escrito em Rust (núcleo e integração com o sistema) e Tauri 2 com React e TypeScript (interface), com SQLite para o histórico local. O documento que guia o projeto, com decisões, arquitetura e regras de segurança, é o [KLYN_GUIDE.md](docs/KLYN_GUIDE.md).

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_architecture.py
pnpm --filter @klyn/desktop typecheck lint test
```

Para contribuir, leia [CONTRIBUTING.md](.github/CONTRIBUTING.md) e o [CLA](docs/CLA.md) (ainda é um rascunho, sem revisão jurídica).

## Licença e créditos

O código é source-available, sob a [PolyForm Noncommercial 1.0.0](LICENSE): dá para ler, usar e modificar para fins não comerciais, mas não para vender nem remover os créditos. Não é software open source no sentido da OSI. O nome e a marca Klyn são protegidos separadamente (veja [TRADEMARKS.md](docs/TRADEMARKS.md)).

Autoria de [Terra47](https://github.com/Terra47).

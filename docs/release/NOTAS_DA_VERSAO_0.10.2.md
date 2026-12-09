# Klyn 0.10.2

Esta versão reúne tudo o que entrou desde a 0.4.2. O Klyn continua gratuito, roda no seu computador, sem conta e sem telemetria.

## Como instalar

1. Baixe `Klyn_0.10.2_x64-setup.exe` abaixo (em **Assets**).
2. Execute o instalador. Ele não é assinado digitalmente, então o Windows pode mostrar **"O Windows protegeu o computador"**. Clique em **Mais informações** e depois em **Executar assim mesmo**.
3. Para conferir o arquivo, compare o SHA-256 com o de `SHA256SUMS.txt`.

Se já tem uma versão antiga instalada, desinstale-a antes.

## O que mudou desde a 0.4.2

- **Desempenho**: filtros e menu por processo, janela de gráfico de 30 ou 120 segundos, taxas de disco e rede, Modo Foco.
- **Memória**: pentes, slots e velocidade configurada, e lista revisada de programas dispensáveis para liberar memória.
- **Armazenamento**: abas Visão geral, Varredura, Pesquisar e Limpeza; varredura com pastas maiores e registros e logs; pesquisa com predefinições, ordenação e seleção múltipla; mover arquivos para outro disco com conferência por SHA-256; aviso no canto e notificação do Windows quando uma varredura longa termina.
- **Inicialização**: filtros, ordenação, selo "Requer administrador", itens pesados destacados, serviços agrupados por sessão com opção de desfazer, e "Arranque limpo" com resumo do antes e depois.
- **Aplicativos**: ordem por tamanho, selos (Store, driver, Xbox), agrupamento por família, filtro de antigos e pouco usados, copiar caminho e abrir pasta.
- **Ferramentas**: resumo de gargalo, equipamento detalhado, eventos com filtros e orientação, relatório com resumo e comparador entre dois relatórios.

## Limitações conhecidas

- Testado no Windows 10 22H2. O Windows 11 é compatível, mas ainda não foi testado numa máquina real.
- Instalador sem assinatura digital (aviso do SmartScreen).
- Ainda não foram validados em muitos computadores: limpeza automática com o Klyn fechado, tabela SMART dos discos, mover arquivos entre discos e a notificação do Windows ao fim da varredura.
- Linux: planejado. Ainda não há versão.

Licença: PolyForm Noncommercial 1.0.0 (código aberto à leitura, uso não comercial). Veja o README.

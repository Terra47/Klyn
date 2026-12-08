# Klyn 0.4.2

Primeira versão pública do Klyn para Windows: um app gratuito para acompanhar e cuidar do seu PC. Tudo roda no seu computador, sem conta, sem telemetria e sem enviar dados.

## Como instalar

1. Baixe `Klyn_0.4.2_x64-setup.exe` abaixo (em **Assets**).
2. Execute o instalador. Ele não é assinado digitalmente (o Klyn é gratuito e não usa certificado), então o Windows pode mostrar **"O Windows protegeu o computador"**. Clique em **Mais informações** e depois em **Executar assim mesmo**. Confira que você baixou desta página.
3. Para conferir o arquivo, compare o SHA-256 com o de `SHA256SUMS.txt`.

Se já tem uma versão antiga instalada, desinstale-a antes.

## O que ele faz

- **Painel**: o disco do logo mostra CPU, memória, GPU e disco em tempo real.
- **Desempenho**: gráficos de CPU, memória e GPU, e os processos que mais consomem, medidos como o Gerenciador de Tarefas.
- **Memória**: detalhes de cache, comprometida e paginação, e uma lista revisada de programas dispensáveis para liberar memória. O Klyn não "limpa a RAM".
- **Armazenamento**: visão geral, varredura (rápida, completa, por disco ou por pasta) com duplicados, pesquisa de arquivos, limpeza com prévia, quarentena com restauração, saúde dos discos (SMART) e projeção de quando o disco enche. A limpeza automática é opcional e vem desligada.
- **Inicialização e Aplicativos**: o que abre com o Windows, serviços, e desinstalação pelo desinstalador do próprio programa.
- **Ferramentas**: hardware, bateria, eventos críticos do Windows e relatório do sistema sem dados pessoais.
- **Temperatura** de CPU e GPU quando uma fonte permite (NVIDIA, HWiNFO, Core Temp, LibreHardwareMonitor e outras). Sem fonte, o Klyn diz que está indisponível em vez de inventar um número.
- Fechar pelo **X** mantém o Klyn na bandeja do Windows (dá para desligar em Configurações).

## Segurança

- Pede permissão de administrador só quando uma ação precisa, e mostra o que vai mudar antes.
- Lista de itens protegidos que o Klyn se recusa a mexer.
- Não usa driver de kernel.

## Limitações conhecidas

- Testado no Windows 10 22H2. O Windows 11 é compatível, mas ainda não foi testado numa máquina real.
- Instalador sem assinatura digital (aviso do SmartScreen).
- A limpeza automática com o Klyn fechado e a tabela SMART dos discos (exige administrador) ainda não foram validadas em muitos computadores.
- Linux: planejado. Ainda não há versão.

Licença: PolyForm Noncommercial 1.0.0 (código aberto à leitura, uso não comercial). Veja o README.

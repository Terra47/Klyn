# Klyn 0.1 — notas da versão (rascunho)

Primeira versão do Klyn, um app gratuito para acompanhar e cuidar do seu PC com Windows. Tudo roda no seu computador, sem conta e sem internet.

## O que ele faz
- **Desempenho**: CPU, memória, GPU e processos em tempo real, medidos do mesmo jeito que o Gerenciador de Tarefas. Sem números inventados: quando algo não está disponível, aparece "—".
- **Armazenamento**: mostra o que ocupa espaço e sugere limpeza com **prévia antes de apagar**. Por padrão, o que você limpa vai para uma quarentena e pode ser restaurado.
- **Memória**: detalhes (cache, comprometida, paginação). O Klyn não "limpa a RAM" porque isso não ajuda de verdade.
- **Inicialização e aplicativos**: o que abre com o Windows (com editor e assinatura), serviços, e desinstalação pelo desinstalador do próprio programa.
- **Ferramentas**: hardware, saúde dos discos, bateria, eventos críticos do Windows, relatório do sistema (sem dados pessoais) e guia para SFC/DISM.
- **Preferências**: backup e restauração em arquivo.

## Segurança em primeiro lugar
- Pede administrador (UAC) só quando uma ação precisa, e mostra o que vai mudar antes.
- Lista de itens protegidos que o Klyn se recusa a mexer.
- Nenhuma conexão de rede, nenhuma telemetria.

## Limitações conhecidas
- O instalador **não é assinado digitalmente**: o Windows pode mostrar um aviso do SmartScreen ("Windows protegeu seu PC"). Clique em "Mais informações" e "Executar assim mesmo" se baixou do site oficial.
- Windows 10 22H2 e Windows 11. Versão Linux ainda parcial (só leitura de métricas e processos).
- Temperatura de GPU/CPU ainda não disponível.
- Klyn Cloud (conta e sincronização) ainda não existe.

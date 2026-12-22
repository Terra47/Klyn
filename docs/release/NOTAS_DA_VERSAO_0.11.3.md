# Klyn 0.11.3

Correções da varredura de bugs, no Windows e no Linux. O Klyn segue gratuito, roda no seu computador, sem conta e sem telemetria.

## O que mudou

**Windows**

- **Encerramento**: o Klyn não trava mais ao sair enquanto uma alteração com administrador está em andamento. "Sair" no ícone da bandeja e no aviso de segundo plano fecha em poucos segundos, e a resposta do auxiliar elevado tem limite de tempo.
- **Launcher**: atualizar ou desinstalar com o Klyn aberto (por exemplo na bandeja) mostra um aviso claro e não altera nada, em vez de falhar ou deixar a pasta pela metade.
- **Aplicativos**: programas instalados por MSI que registram o comando de reparo agora são desinstalados de verdade. A conferência do registro após a desinstalação foi corrigida.
- **Limpeza e Armazenamento**: arquivos do OneDrive e compactados pelo Windows deixam de ser tratados como link. Uma pasta com um arquivo em uso continua apagando os demais itens, e arquivos somente leitura também são apagados.
- **Painel**: as leituras de CPU e dos discos saem da thread principal de trabalho, com os discos relidos a cada 5 segundos.

**Linux**: Lixeira, volumes, rede e CPU, aviso quando o administrador não está disponível, e ajustes do apt e da bandeja. Veja os Pull Requests 51 e 56 a 59.

## Limitações conhecidas

- Encerrar o auxiliar elevado quando ele não responde, a soma de rede com adaptadores virtuais e o limite de profundidade da varredura ficam para uma próxima versão.

Licença: PolyForm Noncommercial 1.0.0. Veja o README.

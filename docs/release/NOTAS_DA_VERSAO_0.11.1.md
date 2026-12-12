# Klyn 0.11.1

Correção de consumo: com a janela escondida na bandeja ou minimizada, o Klyn passa a gastar bem menos processador. O Klyn segue gratuito, roda no seu computador, sem conta e sem telemetria.

## Como instalar

**Windows**: baixe o instalador `Klyn_0.11.1_x64-setup.exe` abaixo. O arquivo não é assinado, então o Windows pode mostrar o aviso do SmartScreen. Clique em **Mais informações** e depois em **Executar assim mesmo**. Compare o SHA-256 com o de `SHA256SUMS.txt`.

## O que mudou

- A leitura de GPU, a mais cara do app, não roda com a janela escondida e fica menos frequente com ela aberta.
- Memória, Painel e a varredura só atualizam por temporizador com a janela visível.
- Os segundos do tempo ligado atualizam duas vezes por segundo e param com a janela escondida.
- A suavização dos números do Painel desenha no máximo 30 quadros por segundo.

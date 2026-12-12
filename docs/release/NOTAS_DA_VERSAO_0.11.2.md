# Klyn 0.11.2

Correções do Linux vistas no primeiro teste em máquina real, mais o menor consumo com a janela oculta da 0.11.1. O Klyn segue gratuito, roda no seu computador, sem conta e sem telemetria.

## Como instalar

**Windows**: baixe `Klyn-Launcher-setup.exe` no Release `launcher-latest` ou o instalador `Klyn_0.11.2_x64-setup.exe` abaixo. O arquivo não é assinado, então o Windows pode mostrar o aviso do SmartScreen. Clique em **Mais informações** e depois em **Executar assim mesmo**.

**Linux (x86_64)**: escolha o formato da sua distribuição na página de download do README.

Compare o SHA-256 com o de `SHA256SUMS.txt`.

## O que mudou

- **Aplicativos (Linux)**: a lista vinha vazia no AppImage. Agora o Klyn lê o banco de pacotes direto dos arquivos (pacman, dpkg, Flatpak e Snap), sem depender de programas no PATH.
- **Saúde dos discos (Linux)**: corrigido o texto cru de tradução. A temperatura do NVMe e do SATA vem do sistema sem permissão especial. A tabela SMART completa é lida pelo `smartctl` e, se precisar de permissão, pelo botão "Ler SMART com permissão de administrador", com uma senha só.
- **Pico de paginação (Linux)**: agora é medido de verdade pelo `/proc/vmstat`.
- **Memória**: os motivos de indisponibilidade em português deixam de aparecer misturados na interface em inglês.

## Limitações conhecidas

- A tabela SMART no Linux precisa do pacote `smartmontools`. Sem ele, a tela mostra a temperatura e avisa que falta o pacote.
- No Fedora e no openSUSE, a lista de aplicativos ainda usa o comando `rpm`.
- Instalado pelo Launcher ou pelo AppImage, o Klyn não faz as operações de administrador.

Licença: PolyForm Noncommercial 1.0.0. Veja o README.

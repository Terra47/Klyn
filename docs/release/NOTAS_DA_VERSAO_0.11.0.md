# Klyn 0.11.0

Primeira versão com o Klyn para Linux. A versão do Windows continua igual em recursos e agora compartilha o mesmo código. O Klyn segue gratuito, roda no seu computador, sem conta e sem telemetria.

## Como instalar

**Windows**: baixe `Klyn-Launcher-setup.exe` no Release `launcher-latest` ou o instalador `Klyn_0.11.0_x64-setup.exe` abaixo. O arquivo não é assinado, então o Windows pode mostrar o aviso do SmartScreen. Clique em **Mais informações** e depois em **Executar assim mesmo**.

**Linux (x86_64)**: escolha o formato da sua distribuição em **Assets**.

| Distribuição | Arquivo |
|---|---|
| Ubuntu, Linux Mint, Debian e derivados | `Klyn-linux-x86_64.deb` (`sudo apt install ./Klyn-linux-x86_64.deb`) |
| Fedora, RHEL, openSUSE e derivados | `Klyn-linux-x86_64.rpm` (`sudo dnf install ./Klyn-linux-x86_64.rpm`) |
| Qualquer distribuição | `Klyn-linux-x86_64.AppImage` ou `Klyn-linux-x86_64.tar.gz` |

Compare o SHA-256 com o de `SHA256SUMS-linux.txt` (Linux) ou `SHA256SUMS.txt` (Windows).

## O que há de novo

- **Linux**: Painel, Desempenho, Memória, Armazenamento, Limpeza com prévia, Inicialização, Aplicativos e Ferramentas, com os mesmos recursos do Windows que o Linux permite. Leituras vêm de /proc, /sys, systemd e journal.
- **Administrador sob demanda**: limpar caches do sistema, alterar serviços e remover pacotes pedem a senha pelo polkit, só no .deb, .rpm e tar.gz instalado com `--system`.
- **Limpeza**: caches do usuário e Lixeira, além de caches do apt, dnf, pacman, zypper e do journal.
- **Launcher**: agora também em AppImage, e o feed publica um pacote para cada sistema.

## Limitações conhecidas

- No Linux, o Klyn foi instalado e aberto em contêineres de Ubuntu, Debian, Fedora, openSUSE e Arch, mas ainda não foi testado em uma máquina real de cada distribuição.
- A tabela SMART dos discos não é lida no Linux, e o reconhecimento de tela cheia do Modo Foco só funciona no X11.
- Instalado pelo Launcher ou pelo AppImage, o Klyn não faz as operações de administrador.
- Não há versão para ARM nem para Alpine (musl).
- Windows: testado no Windows 10 22H2.

Licença: PolyForm Noncommercial 1.0.0. Veja o README.

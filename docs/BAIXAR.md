<p align="center">
  <img src="images/baixar-topo.png" alt="Baixar o Klyn. Launcher, instaladores e pacotes para cada sistema." width="100%">
</p>

<p align="center">
  Português · <a href="DOWNLOAD.en.md">English</a>
  ·  <a href="../README.md">Voltar ao README</a>
  ·  <a href="https://github.com/Terra47/Klyn/releases">Todas as versões</a>
</p>

O Klyn roda no Windows 10 e 11 e no Linux (x86_64). Há dois caminhos: o **Klyn Launcher**, que instala e atualiza o Klyn sozinho, e os **pacotes diretos**, para quem prefere o gerenciador de pacotes da distribuição.

Nenhum arquivo é assinado digitalmente (o projeto é gratuito e não usa certificado). Confira o SHA-256 de cada arquivo, como mostra a seção [Conferir o arquivo](#conferir-o-arquivo).

<h2><a name="escolher-o-formato"></a><img src="images/baixar-divisor-01.png" alt="Escolher o formato" width="100%"></h2>

| Sistema | Recomendado | Alternativas |
|---|---|---|
| Windows 10 e 11 | Launcher (`Klyn-Launcher-setup.exe`) | Instalador direto do Release |
| Ubuntu, Linux Mint, Pop!_OS, Zorin, Debian e derivados | `.deb` | Launcher (AppImage), tar.gz |
| Fedora, RHEL, Rocky, AlmaLinux, openSUSE e derivados | `.rpm` | Launcher (AppImage), tar.gz |
| Arch Linux, Manjaro, EndeavourOS | tar.gz com `--system` | Launcher (AppImage) |
| Qualquer outra distribuição com glibc | Launcher (AppImage) | tar.gz |

O Launcher instala o Klyn na pasta do seu usuário, sem administrador e sem `sudo`, e por isso **não inclui as operações que exigem administrador** (limpar caches do sistema, alterar serviços, remover pacotes). Para tê-las, use `.deb`, `.rpm` ou o tar.gz com `--system`.

<h2><a name="windows"></a><img src="images/baixar-divisor-02.png" alt="Windows" width="100%"></h2>

1. Baixe o [`Klyn-Launcher-setup.exe`](https://github.com/Terra47/Klyn/releases/download/launcher-latest/Klyn-Launcher-setup.exe).
2. Execute. O Windows pode mostrar o aviso do SmartScreen, porque o arquivo não é assinado: escolha **Mais informações** e depois **Executar assim mesmo**.
3. No Launcher, clique em instalar. O Klyn fica em `%LocalAppData%\Klyn`.

<h2><a name="linux"></a><img src="images/baixar-divisor-03.png" alt="Linux" width="100%"></h2>

Os links abaixo apontam sempre para a versão mais recente. Os comandos baixam o arquivo na pasta atual.

### Ubuntu, Linux Mint, Debian e derivados (`.deb`)

```sh
curl -LO https://github.com/Terra47/Klyn/releases/latest/download/Klyn-linux-x86_64.deb
sudo apt install ./Klyn-linux-x86_64.deb
```

O `apt` instala as dependências (WebKitGTK 4.1, GTK 3 e polkit). Para remover: `sudo apt remove klyn`.

### Fedora, RHEL, Rocky e AlmaLinux (`.rpm`)

```sh
curl -LO https://github.com/Terra47/Klyn/releases/latest/download/Klyn-linux-x86_64.rpm
sudo dnf install ./Klyn-linux-x86_64.rpm
```

### openSUSE (`.rpm`)

```sh
curl -LO https://github.com/Terra47/Klyn/releases/latest/download/Klyn-linux-x86_64.rpm
sudo zypper --no-gpg-checks install ./Klyn-linux-x86_64.rpm
```

O `--no-gpg-checks` é necessário porque o arquivo não é assinado.

### Launcher (AppImage)

Funciona em qualquer distribuição com glibc 2.35 ou mais nova e WebKitGTK 4.1.

```sh
curl -LO https://github.com/Terra47/Klyn/releases/download/launcher-latest/Klyn-Launcher-x86_64.AppImage
chmod +x Klyn-Launcher-x86_64.AppImage
./Klyn-Launcher-x86_64.AppImage
```

O Klyn é instalado em `~/.local/share/klyn` e ganha uma entrada no menu de aplicativos.

### tar.gz (qualquer distribuição, inclusive Arch)

```sh
curl -LO https://github.com/Terra47/Klyn/releases/latest/download/Klyn-linux-x86_64.tar.gz
tar -xzf Klyn-linux-x86_64.tar.gz
cd klyn-*-linux-x86_64
./install.sh                 # só para o seu usuário, sem administrador
sudo ./install.sh --system   # para todos, em /usr/local, com as operações de administrador
```

No Arch, instale antes as dependências: `sudo pacman -S webkit2gtk-4.1 gtk3 polkit`. Para remover, rode `./uninstall.sh` (ou `sudo ./uninstall.sh --system`) na mesma pasta.

### AppImage do Klyn, AUR e Flatpak

O AppImage do próprio Klyn (`Klyn-linux-x86_64.AppImage`) está no Release, mas só faz as leituras: não tem as operações de administrador. O pacote do AUR (`klyn-bin`) e o Flatpak têm arquivos prontos neste repositório, em [`packaging/`](../packaging), e **ainda não foram publicados** no AUR nem no Flathub. O Flatpak roda numa caixa isolada, enxerga só os processos da própria caixa e não faz operações de administrador.

<h2><a name="o-que-cada-formato-faz"></a><img src="images/baixar-divisor-04.png" alt="O que cada formato faz" width="100%"></h2>

| Recurso | `.deb`, `.rpm` e tar.gz `--system` | Launcher, AppImage e tar.gz do usuário |
|---|---|---|
| Painel, Desempenho, Memória, Armazenamento, Ferramentas | Sim | Sim |
| Limpeza de arquivos do usuário, com prévia | Sim | Sim |
| Limpar caches do sistema (apt, dnf, journal) | Sim, com senha de administrador | Não |
| Alterar serviços e remover pacotes | Sim, com senha de administrador | Não |
| Atualização | Pelo gerenciador de pacotes (baixe a nova versão) | Pelo Launcher |

<h2><a name="requisitos-e-testes"></a><img src="images/baixar-divisor-05.png" alt="Requisitos e testes" width="100%"></h2>

- x86_64 (64 bits). Não há versão para ARM nem para 32 bits.
- Linux com glibc 2.35 ou mais nova (Ubuntu 22.04, Debian 12, Fedora 41 ou equivalentes e posteriores).
- WebKitGTK 4.1 e GTK 3. Os pacotes `.deb` e `.rpm` trazem as dependências sozinhos.
- X11 ou Wayland. O reconhecimento de programas em tela cheia (Modo Foco) só funciona no X11.
- Alpine (musl) e NixOS não são cobertos por enquanto.

**O que foi testado.** A cada alteração, o `.deb` e o `.rpm` são instalados em contêineres de Ubuntu 22.04 e 24.04, Debian 12 e 13, Fedora 41 e 42 e openSUSE Tumbleweed, e o tar.gz no Arch Linux. O Klyn também é aberto numa tela virtual. Isso prova que as dependências se resolvem e que o programa inicia. Não substitui o teste em uma máquina real de cada distribuição: relatos são bem-vindos nas [issues](https://github.com/Terra47/Klyn/issues).

<h2><a name="conferir-o-arquivo"></a><img src="images/baixar-divisor-06.png" alt="Conferir o arquivo" width="100%"></h2>

No Linux, baixe também o `SHA256SUMS-linux.txt` do mesmo Release e rode, na pasta dos arquivos:

```sh
sha256sum -c --ignore-missing SHA256SUMS-linux.txt
```

No Windows, compare o resultado do PowerShell com o do `SHA256SUMS.txt`:

```powershell
Get-FileHash Klyn-Launcher-setup.exe -Algorithm SHA256
```

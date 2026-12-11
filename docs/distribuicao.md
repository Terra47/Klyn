# Distribuição (launcher)

Estrutura preparada para o modelo "launcher primeiro": um programa pequeno instala, atualiza e abre o Klyn.

| Peça | Local | Função |
| --- | --- | --- |
| `klyn-distribution` | `crates/klyn-distribution` | Lê o feed, compara versões (SemVer), baixa em fluxo com progresso, confere tamanho e SHA-256 (crate `sha2`) e extrai o ZIP só dentro da pasta de destino. Única crate com acesso à rede. |
| Launcher | `apps/launcher` | Aplicativo Tauri 2 com interface em TypeScript. Chama `klyn-distribution`; a janela web não faz requisições. |
| Tokens de design | `packages/brand` | CSS compartilhado entre o aplicativo e o launcher. |
| Feed | `feed.json` (raiz do repositório, publicado) | Descreve a versão mais recente. Formato em `docs/distribution/feed.schema.json`; exemplo em `docs/distribution/feed.example.json`. |

## Regras

- Somente `klyn-distribution` declara bibliotecas de rede (`scripts/check_architecture.py` falha caso contrário), e o aplicativo principal não alcança nenhuma delas.
- O endereço do feed é fixo no launcher (`raw.githubusercontent.com/Terra47/Klyn/main/feed.json`). Só HTTPS é aceito, inclusive em redirecionamentos.
- A pasta de instalação é `%LocalAppData%\Klyn` no Windows e `$XDG_DATA_HOME/klyn` (`~/.local/share/klyn`) no Linux. Não exige administrador nem `sudo`.
- A extração recusa caminhos absolutos, `..`, unidade, barra invertida e ligações simbólicas, e limita número de arquivos e tamanho descompactado.
- O pacote esperado é um ZIP com o executável na raiz: `klyn-desktop.exe` no Windows e `klyn-desktop` no Linux.

## Estado

O `feed.json` da raiz é gerado por `scripts/feed/make_feed.py` a partir dos pacotes ZIP (tamanho e SHA-256 calculados do arquivo real). O workflow `desktop-package.yml` monta os ZIP de Windows e de Linux e o feed com uma entrada por plataforma (`windows-x86_64` e `linux-x86_64`).

## Linux

| Peça | Arquivos |
| --- | --- |
| Pacote do launcher (ZIP) | `desktop-package.yml`, job `zip-linux`: só `klyn-desktop`. Instalação na pasta do usuário, sem o auxiliar de administrador. |
| Launcher (AppImage) | `launcher-linux.yml` e `apps/launcher/src-tauri/tauri.linux.conf.json`. |
| .deb, .rpm, AppImage e tar.gz do Klyn | `linux-packages.yml`, `apps/desktop/src-tauri/tauri.linux.conf.json` e `packaging/linux/`. Incluem o `klyn-helper` em `/usr/bin` e a ação do polkit `app.klyn.helper.run`. |
| AUR | `packaging/arch/PKGBUILD`. `scripts/linux/atualizar-pacotes.sh` preenche versão e hash no Release. |
| Flatpak | `flatpak.yml` e `packaging/flatpak/`: compilado do código-fonte, sem rede, publicado como `Klyn-linux-x86_64.flatpak` no Release. Não vai ao Flathub. |
| Teste de instalação | `scripts/linux/testar-instalacao.sh`, executado em contêineres de Ubuntu, Debian, Fedora, openSUSE e Arch pelo `linux-packages.yml`. |

Operações de administrador (limpar caches do sistema, alterar serviços, remover pacotes) só funcionam quando o `klyn-helper` e todas as pastas acima dele pertencem ao root. Por isso ficam desativadas na instalação do launcher, no AppImage e no Flatpak, e o Klyn informa o motivo na tela.

## Nomes de scripts e workflows

| Escopo | Arquivos |
| --- | --- |
| Compartilhado | `.github/workflows/ci.yml`, `scripts/check_architecture.py` |
| Aplicativo principal | `.github/workflows/desktop-installer.yml`, `.github/workflows/desktop-release.yml`, `scripts/desktop/` |
| Launcher | `.github/workflows/launcher-installer.yml`, `launcher-release.yml` (Windows) e `launcher-linux.yml` (Linux). |

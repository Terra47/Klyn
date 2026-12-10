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
- O endereço do feed é fixo no launcher (`raw.githubusercontent.com/Terra47/Klyn/main/feed.json`). Só HTTPS é aceito, inclusive em redirecionamentos. A única exceção é `http://` para `localhost`, `127.0.0.1` ou `[::1]`, usada em testes locais, sem seguir redirecionamentos. A variável `KLYN_FEED_URL` só tem efeito se apontar para um desses endereços locais; qualquer outro valor é ignorado. Toda requisição leva `Cache-Control: no-cache`.
- Antes de trocar os arquivos, o launcher pede ao Klyn aberto que feche (`taskkill` sem `/F` no Windows, `SIGTERM` no Linux) e espera até 15 segundos. Se não fechar, a instalação para sem mudar nada. Nunca há encerramento forçado.
- Depois de instalar, o launcher grava `integrity.json` com o SHA-256 de cada arquivo de `app/`. "Verificar arquivos" confere todos eles, e a desinstalação remove a lista.
- A pasta de instalação é `%LocalAppData%\Klyn` (`versions\<versão>\` e `current.txt`). Não exige administrador.
- A extração recusa caminhos absolutos, `..`, unidade, barra invertida e ligações simbólicas, e limita número de arquivos e tamanho descompactado.
- O pacote esperado é um ZIP com `klyn-desktop.exe` na raiz.

## Estado

O `feed.json` real ainda não existe: depende de publicar o primeiro pacote ZIP (hoje as versões saem como instalador NSIS). Ao publicá-lo, calcular o SHA-256 e o tamanho do arquivo de verdade e preencher o feed.

## Nomes de scripts e workflows

| Escopo | Arquivos |
| --- | --- |
| Compartilhado | `.github/workflows/ci.yml`, `scripts/check_architecture.py` |
| Aplicativo principal | `.github/workflows/desktop-installer.yml`, `.github/workflows/desktop-release.yml`, `scripts/desktop/` |
| Launcher | Previsto `launcher-*.yml` e `scripts/launcher/`; ainda não há build de distribuição do launcher, só a checagem dele no `ci.yml`. |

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
- O endereço padrão do feed é `raw.githubusercontent.com/Terra47/Klyn/main/feed.json`. A variável de ambiente `KLYN_FEED_URL` o substitui, para testes locais. Só HTTPS é aceito, exceto HTTP em `localhost`, `127.0.0.1` e `[::1]`.
- A pasta de instalação é `%LocalAppData%\Klyn`, com `app\`, `temp\`, `state.json` e `integrity.json`. Não exige administrador.
- A atualização baixa para `temp\`, confere tamanho e SHA-256, pede que o Klyn feche se estiver aberto, extrai em `temp\staging` e troca `app\` por renomeação. Se a conferência ou a extração falhar, `app\` não é alterada.
- `integrity.json` guarda o SHA-256 de cada arquivo extraído; `verify_integrity` compara `app\` com ele.
- A extração recusa caminhos absolutos, `..`, unidade, barra invertida e ligações simbólicas, e limita número de arquivos e tamanho descompactado.
- O pacote esperado é um ZIP com `Klyn.exe` (ou `klyn-desktop.exe`) na raiz.

## Estado

O `feed.json` real ainda não existe: depende de publicar o primeiro pacote ZIP (hoje as versões saem como instalador NSIS). Ao publicá-lo, calcular o SHA-256 e o tamanho do arquivo de verdade e preencher o feed.

## Nomes de scripts e workflows

| Escopo | Arquivos |
| --- | --- |
| Compartilhado | `.github/workflows/ci.yml`, `scripts/check_architecture.py` |
| Aplicativo principal | `.github/workflows/desktop-installer.yml`, `.github/workflows/desktop-release.yml`, `scripts/desktop/` |
| Launcher | Previsto `launcher-*.yml` e `scripts/launcher/`; ainda não há build de distribuição do launcher, só a checagem dele no `ci.yml`. |

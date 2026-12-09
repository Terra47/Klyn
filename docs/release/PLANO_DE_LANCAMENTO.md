# Fase 12: o que falta para lançar

Os itens abaixo dependem de conta externa, dinheiro, publicação ou terceiros. Cada um é decisão ou ação de Terra47.

| Item do guia | Situação | O que fazer |
|---|---|---|
| Instalador final | NSIS gerado pelo CI a cada PR (`klyn-instalador-nsis`), sem assinatura (decisão de Terra47) | Baixar o artefato do último PR/execução do workflow "Instalador (NSIS)" (`desktop-installer.yml`) |
| Updater assinado | Não implementado (não há servidor; o updater do Tauri exige chave de assinatura própria e um local de hospedagem) | Decidir se quer auto-atualização e onde hospedar |
| Amostras à Microsoft (falso positivo) | Não enviado | Enviar o instalador em https://www.microsoft.com/wdsi/filesubmission depois de cada versão |
| Site com download/documentação/privacidade | Não criado | Escolher hospedagem (ex.: GitHub Pages, gratuito) e domínio; textos prontos em `docs/` e `TRADEMARKS.md` |
| Notas de versão | Uma por versão em `docs/release/` | Escrever a cada release |
| Marca registrada | Não pedida | Pedido no INPI (custo e procurador) |
| Suporte e reporte de falhas | `SECURITY.md` e Issues do GitHub | Confirmar o e-mail/canal de segurança |
| Release público no GitHub | Publicados v0.4.2 e v0.10.2 | Publicar cada versão nova pelo workflow de release |
| Linux (AppImage/.deb/.rpm) | Não gerado | Depende de concluir a Fase 10 e testar em Ubuntu/Fedora |

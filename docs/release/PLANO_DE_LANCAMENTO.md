# Fase 12 — o que falta para lançar (preparado em modo autônomo)

Nada abaixo foi feito por mim porque envolve conta externa, dinheiro, publicação ou terceiros. Cada item é uma decisão ou ação da Terra.

| Item do guia | Situação | O que fazer |
|---|---|---|
| Instalador final | NSIS gerado pelo CI a cada PR (`klyn-instalador-nsis`), **sem assinatura** (decisão da Terra) | Baixar o artefato do último PR/execução do workflow `installer` |
| Updater assinado | **Não implementado** (não há servidor; o updater do Tauri exige chave de assinatura própria e um local de hospedagem) | Decidir se quer auto-atualização e onde hospedar |
| Amostras à Microsoft (falso positivo) | Não enviado | Enviar o instalador em https://www.microsoft.com/wdsi/filesubmission depois de cada versão |
| Site com download/documentação/privacidade | Não criado | Escolher hospedagem (ex.: GitHub Pages, gratuito) e domínio; textos prontos em `docs/` e `TRADEMARKS.md` |
| Notas de versão | Rascunho em `NOTAS_DA_VERSAO_0.1.md` | Revisar e publicar |
| Marca registrada | Não pedida | Pedido no INPI (custo e procurador) |
| Suporte e reporte de falhas | `SECURITY.md` e Issues do GitHub | Confirmar o e-mail/canal de segurança |
| Release público no GitHub | **Não criado** | Só a Terra decide quando publicar |
| Linux (AppImage/.deb/.rpm) | Não gerado | Depende de concluir a Fase 10 e testar em Ubuntu/Fedora |

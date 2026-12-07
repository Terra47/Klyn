# Klyn Cloud — plano preparado (Fase 9)

Rascunho preparado em modo autônomo. **Nada aqui foi publicado nem contratado.** O Klyn continua 100% funcional offline e sem conta; a nuvem é opcional e fica atrás de uma chave (feature flag) desligada por padrão.

## O que já existe (local, sem rede)
- Backup e restauração das preferências em arquivo (Configurações). Não inclui histórico nem arquivos; exclusão permanente nunca é restaurada.
- Relatório do sistema exportável (Ferramentas), sem dados pessoais.

## Decisões que precisam da Terra (não tomadas)
1. Hospedagem e provedor de identidade (OIDC + PKCE): custo e conta externa.
2. Quais recursos são premium e o preço (o projeto hoje é gratuito e não comercial).
3. Política de privacidade e termos: revisão jurídica (LGPD).
4. Backup cifrado na nuvem: escolher biblioteca de criptografia (dependência fora do §12 do guia).

## Princípios (valem quando for implementar)
- Tokens somente no cofre do sistema (`keyring`), nunca em arquivo.
- Login pelo navegador do sistema (nunca formulário de senha dentro do app).
- Dados mínimos: preferências e relatórios que a pessoa escolher enviar, cifrados no cliente.
- Exclusão de conta e exportação de dados (LGPD) desde a primeira versão.
- Nenhuma telemetria sem consentimento explícito.

## Esboço da API `/v1`
Ver `openapi.yaml` (rascunho, não implementado).

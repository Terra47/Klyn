<p align="center">
  <img src="docs/images/banner.svg" alt="Klyn. Cuide do seu PC sem adivinhação." width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img alt="Licença: PolyForm Noncommercial 1.0.0" src="https://img.shields.io/badge/licen%C3%A7a-PolyForm%20Noncommercial-444444"></a>
  <a href="https://github.com/Terra47/Klyn/releases/latest"><img alt="Última versão" src="https://img.shields.io/github/v/release/Terra47/Klyn?color=444444"></a>
  <img alt="Plataforma: Windows 10 e 11" src="https://img.shields.io/badge/plataforma-Windows%2010%20%C2%B7%2011-444444">
  <img alt="Linux: planejado" src="https://img.shields.io/badge/Linux-planejado-444444">
</p>

<p align="center">
  Português · <a href="README.en.md">English</a>
</p>

# Klyn

O Klyn é um aplicativo gratuito para Windows que mostra o que está acontecendo no seu computador e ajuda a mantê-lo em ordem. Você vê CPU, memória, GPU e disco em tempo real, descobre o que ocupa espaço, o que abre junto com o Windows e o que pode ser limpo, e só muda alguma coisa depois de ver a prévia.

Ele foi feito para quem quer entender o PC sem precisar de um monte de programas, e sem aquele medo de "otimizadores" que prometem milagres. Tudo roda no seu computador: não tem conta, não tem telemetria, e nenhum dado seu sai da máquina.

**Nesta página:** [Por que existe](#por-que-existe) · [Instalação](#instalação) · [O que ele faz](#o-que-ele-faz) · [Como ele trabalha](#como-ele-trabalha) · [Segurança e privacidade](#segurança-e-privacidade) · [Perguntas frequentes](#perguntas-frequentes) · [Desenvolvimento](#desenvolvimento) · [Licença](#licença-e-créditos)

## Capturas

<p align="center">
  <img src="docs/images/captura-painel.png" alt="Painel do Klyn: o disco do logo preenchido pelo uso de CPU, memória, GPU e disco, com a mensagem Tudo em ordem." width="100%">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/captura-desempenho.png" alt="Tela Desempenho com gráficos de CPU, memória e GPU e a lista de processos."></td>
    <td width="50%"><img src="docs/images/captura-memoria.png" alt="Tela Memória com o anel de uso, cache e memória livre e o commit."></td>
  </tr>
</table>

<p align="center"><sub>Capturas com dados de demonstração, feitas para este README. Os números não são medições de um computador real.</sub></p>

## Por que existe

Os programas de "limpeza" costumam prometer mais do que entregam: limpam a memória (o que não ajuda), apagam coisas sem avisar e escondem de onde vem cada número. O Klyn faz o contrário. Mede do mesmo jeito que o Gerenciador de Tarefas, diz de onde veio cada dado, e quando uma leitura não existe no seu computador ele escreve "indisponível" e explica o motivo, em vez de inventar um valor.

## Instalação

Você precisa de Windows 10 (22H2) ou Windows 11.

1. Abra a [página de versões](https://github.com/Terra47/Klyn/releases/latest) e baixe o arquivo `Klyn_..._x64-setup.exe`.
2. Execute o instalador. Se já tinha uma versão antiga, desinstale-a antes.
3. Se o Windows mostrar **"O Windows protegeu o computador"**, clique em **Mais informações** e depois em **Executar assim mesmo**.

### Sobre o aviso do Windows

O Klyn é gratuito e não usa certificado de assinatura de código, que é pago e anual. Por isso o SmartScreen, que desconfia de qualquer programa novo e sem assinatura, mostra esse aviso. Ele não quer dizer que o arquivo seja perigoso. Baixe só desta página e, se quiser conferir, compare o SHA-256 do instalador com o do arquivo `SHA256SUMS.txt` da mesma versão. O código-fonte inteiro está neste repositório.

Para desinstalar, use **Configurações do Windows → Aplicativos**, como qualquer programa.

## O que ele faz

| Tela | O que você encontra |
|---|---|
| **Painel** | O disco do logo mostra CPU, memória, GPU e disco ao vivo. Diz "Tudo em ordem." ou o que merece atenção. |
| **Desempenho** | Gráficos de CPU, memória e GPU (tempo real ou últimos 120 s) e os processos que mais consomem. |
| **Memória** | Cache, memória comprometida e paginação. Lista revisada de programas dispensáveis para liberar memória, com prévia. |
| **Armazenamento** | Visão geral, varredura (rápida, completa, por disco ou por pasta), arquivos duplicados, pesquisa, limpeza com prévia, quarentena com restauração, saúde dos discos (SMART) e previsão de quando o disco enche. |
| **Inicialização** | O que abre com o Windows, com o impacto medido e a assinatura de cada item, e os serviços, com a configuração anterior guardada para restaurar. |
| **Aplicativos** | Programas instalados, com desinstalação pelo desinstalador do próprio programa e sugestão de restos para limpar. |
| **Ferramentas** | Hardware, bateria, eventos críticos do Windows, guia de reparo do sistema (SFC e DISM) e um relatório sem dados pessoais. |
| **Configurações** | Tema claro ou escuro, idioma (português e inglês), animação de abertura, modo administrador, segundo plano e backup das preferências. |

Outros detalhes que valem saber:

- **Temperatura.** O Windows não entrega a temperatura da CPU sem um driver do fabricante, e o Klyn nunca instala nem carrega drivers de kernel. Ele lê a temperatura quando você já tem um programa de sensores aberto (HWiNFO, Core Temp, LibreHardwareMonitor), na GPU NVIDIA, ou pela zona térmica do Windows (aproximada). Sem nenhuma fonte, aparece "indisponível" e um guia para ativar.
- **Segundo plano.** Fechar pelo **X** deixa o Klyn na bandeja, ao lado do relógio (em "Mostrar ícones ocultos"). Pelo menu do ícone você abre ou sai de verdade. Dá para desligar isso em Configurações.
- **Limpeza automática.** É opcional e vem desligada. Quando ligada, roda com o Klyn fechado, só nas categorias que você permitir, nunca apaga de forma definitiva e por padrão só mexe em arquivos com mais de 7 dias.

## Como ele trabalha

<p align="center">
  <img src="docs/images/fluxo.svg" alt="Cinco passos: medir, explicar, prévia, confirmar, desfazer." width="100%">
</p>

1. **Medir.** Lê o que o próprio Windows informa e diz de onde veio cada número.
2. **Explicar.** Cada tela diz o que o valor significa. Memória "em uso" alta, por exemplo, costuma ser normal.
3. **Prévia.** Antes de apagar, desinstalar ou desligar algo, o Klyn mostra o que vai mudar.
4. **Confirmar.** Quem decide é você. O Klyn só pede permissão de administrador (UAC) quando uma ação realmente precisa.
5. **Desfazer.** Por padrão a limpeza vai para uma quarentena e pode ser restaurada. Apagar de vez é uma opção que você liga.

## Segurança e privacidade

- Sem conta, sem telemetria e sem conexão de rede para enviar dados. A única vez que algo abre a internet é quando você clica para abrir a página oficial de um programa de sensores, no seu navegador.
- Existe uma lista de itens protegidos (pastas do sistema, processos e serviços críticos) que o Klyn se recusa a mexer, mesmo que você peça.
- O app abre sem permissões de administrador. Um ajudante separado pede elevação só para o que precisa.
- Sem driver de kernel, nunca.
- Para relatar uma falha de segurança, veja [SECURITY.md](SECURITY.md).

## Perguntas frequentes

**É seguro?** O código está aberto para leitura e o app protege os itens críticos do sistema. Ainda assim, é uma versão inicial, testada principalmente no Windows 10. Se for apagar algo importante, use a quarentena, que é o padrão.

**Por que não limpa a RAM?** Porque não adianta. O Windows usa a memória livre como cache e a devolve quando um programa pede. Forçar a limpeza só faz o computador recarregar dados do disco. O Klyn oferece, no lugar, uma lista de programas que dá para fechar com segurança.

**Por que o Windows avisou na instalação?** Veja [Sobre o aviso do Windows](#sobre-o-aviso-do-windows).

**Funciona no Windows 11?** Foi feito para os dois, mas até agora só foi testado numa máquina real com Windows 10.

**E no Linux?** Está planejado, mas ainda não existe versão. Hoje o código só lê CPU, memória e processos no Linux.

**Posso usar na minha empresa?** A licença não permite uso comercial. Veja abaixo.

## Desenvolvimento

O Klyn é escrito em Rust (núcleo e integração com o sistema) e Tauri 2 com React e TypeScript (interface), com SQLite para o histórico local. O documento que guia o projeto, com decisões, arquitetura e regras de segurança, é o [KLYN_MASTER_GUIDE.md](KLYN_MASTER_GUIDE.md).

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_architecture.py
pnpm --filter @klyn/desktop typecheck lint test
```

Para contribuir, leia [CONTRIBUTING.md](CONTRIBUTING.md) e o [CLA](CLA.md) (ainda é um rascunho, sem revisão jurídica).

## Licença e créditos

O código é **source-available** sob a [PolyForm Noncommercial 1.0.0](LICENSE): você pode ler, usar e modificar para fins não comerciais, mas não pode vender nem tirar os créditos. Não é software open source no sentido da OSI. O nome e a marca **Klyn** são protegidos separadamente (veja [TRADEMARKS.md](TRADEMARKS.md)).

Feito por [Terra](https://github.com/Terra47).

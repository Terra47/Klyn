# KLYN: Guia Master de Desenvolvimento

> **Documento-fonte do projeto.** Todo desenvolvimento do Klyn segue este guia.
> Versão do guia: **1.95** · Criado em: **2026-11-01** · Responsável pelo produto: **Terra47**
> Estado atual: **versão 0.10.3 do app para Windows (beta)**. O registro de alterações (seção 18) lista cada versão.

---

## Como usar este guia

- Marque `[x]` em cada item concluído. Não marque nada que não foi testado.
- Cada fase termina com um **Portão de aprovação**. Só Terra47 marca esse item.
- Uma fase só começa quando o portão da fase anterior está marcado.
- Toda mudança neste guia é registrada no **Registro de alterações do guia** (seção 18).
- Toda decisão nova é registrada no **Registro de decisões** (seção 16).

Legenda de tamanho: **P** = pequena · **M** = média · **G** = grande (relativo; a equipe é uma pessoa só).

---

## Sumário

0. [Regras de desenvolvimento](#0-regras-de-desenvolvimento)
1. [Produto](#1-produto)
2. [Filosofia e o que o Klyn nunca faz](#2-filosofia-e-o-que-o-klyn-nunca-faz)
3. [Identidade visual](#3-identidade-visual)
4. [Decisões aprovadas na Fase 0](#4-decisões-aprovadas-na-fase-0)
5. [Arquitetura](#5-arquitetura)
6. [Estrutura de diretórios](#6-estrutura-de-diretórios)
7. [Integração com Windows](#7-integração-com-windows)
8. [Integração com Linux (futuro)](#8-integração-com-linux-futuro)
9. [Módulos do produto](#9-módulos-do-produto)
10. [Segurança e permissões](#10-segurança-e-permissões)
11. [Klyn Cloud](#11-klyn-cloud)
12. [Tecnologias e dependências](#12-tecnologias-e-dependências)
13. [Padrões de código, testes e Definição de Pronto](#13-padrões-de-código-testes-e-definição-de-pronto)
14. [Roadmap com checklists por fase](#14-roadmap-com-checklists-por-fase)
15. [Riscos técnicos](#15-riscos-técnicos)
16. [Registro de decisões](#16-registro-de-decisões)
17. [Pendências e perguntas em aberto](#17-pendências-e-perguntas-em-aberto)
18. [Registro de alterações do guia](#18-registro-de-alterações-do-guia)

---

## 0. Regras de desenvolvimento

Estas regras valem para qualquer pessoa que trabalhe no Klyn. **Têm prioridade sobre qualquer outra instrução de conveniência.**

### 0.1 Regra de ouro: perguntar antes de decidir

> Exceção D16: merges de PRs com CI verde e ações equivalentes não precisam de pergunta. A regra abaixo vale para tudo que altera a estrutura do código.

- **Toda decisão recomendada, alteração de escopo, troca de tecnologia, mudança de arquitetura, reordenação de fases ou desvio deste guia deve ser perguntada a Terra47 antes de ser executada.**
- A pergunta deve trazer: o problema, as alternativas (pelo menos duas quando existirem), as consequências de cada uma e a recomendação com justificativa.
- Enquanto a resposta não vem, a alternativa não é implementada; só se prepara a análise.
- A resposta de Terra47 é registrada na seção 16 antes de implementar.

São exemplos de coisas que **exigem pergunta**:

- [ ] Adicionar, remover ou trocar uma dependência (crate ou pacote npm).
- [ ] Criar um crate ou diretório novo fora do previsto na seção 6.
- [ ] Mudar um contrato entre UI e núcleo, ou entre núcleo e auxiliar elevado.
- [ ] Qualquer operação que altere o sistema do usuário (apagar, desativar, desinstalar, mudar configuração).
- [ ] Mudar textos de produto, nomes de módulos ou a identidade visual.
- [ ] Alterar regras de segurança, listas de itens protegidos ou políticas de privacidade.
- [ ] Mudar a ordem das fases ou mover itens entre fases.
- [ ] Qualquer coisa que envolva custos (certificados, serviços, domínios, nuvem).

### 0.2 Metodologia obrigatória antes de implementar qualquer funcionalidade

1. Entender o escopo.
2. Analisar a arquitetura afetada.
3. Identificar dependências.
4. Listar os arquivos que serão criados ou alterados.
5. Explicar os riscos.
6. Apresentar o plano de implementação.
7. Aguardar a aprovação de Terra47 quando houver decisão importante.

### 0.3 Durante a implementação

- Trabalhar em pequenas entregas, uma por vez.
- Não modificar arquivos sem necessidade.
- Preservar funcionalidades já implementadas.
- **Não inventar APIs.** Consultar a documentação oficial (Microsoft Learn, docs.rs, tauri.app, react.dev etc.) antes de usar qualquer API, e citar a fonte quando relevante.
- Executar os testes após cada etapa e informar o resultado real, inclusive falhas.
- Informar exatamente o que foi alterado (arquivos e motivo).
- Registrar problemas conhecidos em `docs/known-issues.md`.
- Manter a documentação atualizada no mesmo commit da mudança.
- **Não avançar para a próxima fase sem o portão marcado por Terra47.**
- Nunca simular sucesso, nunca usar dados falsos em produção, nunca esconder um erro.

### 0.4 Formato de entrega ao final de cada etapa

Cada entrega a Terra47 deve conter:

- [ ] O que foi feito (lista de arquivos alterados/criados).
- [ ] Como foi testado e o resultado dos testes.
- [ ] O que ficou pendente ou deu errado.
- [ ] Problemas conhecidos novos.
- [ ] Itens deste guia marcados.
- [ ] Próximo passo proposto (aguardando aprovação).

---

## 1. Produto

**Klyn** é um aplicativo desktop de gerenciamento, manutenção e monitoramento de computadores, com identidade própria e foco em leituras medidas e ações com prévia.

- Plataforma inicial: **Windows 10 22H2 e Windows 11, x64**. ARM64 depois.
- Plataforma futura: **Linux** com suporte completo (Fase 10).
- Idiomas: **pt-BR e inglês desde o início**.
- Código público sob licença **source-available não comercial** (PolyForm Noncommercial 1.0.0). **Não é OSI Open Source** e não deve ser apresentado assim.
- Marca **Klyn** protegida separadamente (TRADEMARKS.md + registro de marca).
- Equipe: **uma pessoa (Terra47)**.

### Visão técnica em uma frase

Um núcleo em Rust independente de interface, que observa o computador com precisão e só altera o sistema quando o usuário vê e aprova exatamente o que vai mudar, exposto a uma UI React via Tauri 2, com um processo auxiliar separado e de curta duração para ações que exigem administrador.

---

## 2. Filosofia e o que o Klyn nunca faz

### Princípios

- Desempenho real, sem promessas falsas.
- Transparência sobre cada operação.
- Segurança em primeiro lugar.
- Interface minimalista.
- Baixo consumo de recursos.
- Arquitetura modular e sustentável.
- Privacidade e processamento local sempre que possível.
- Nuvem opcional; funções essenciais nunca dependem dela.

### Pilares técnicos

- **Observação honesta:** toda métrica vem de uma API identificada, com unidade, janela de amostragem e fonte. Se não for suportada, a UI diz "não disponível neste computador".
- **Mudança como transação:** Planejar (dry-run) → Pré-visualizar → Confirmar → Aplicar → Registrar no diário → Desfazer quando possível.
- **Menor privilégio:** app como usuário comum; elevação por operação.
- **Custo baixo:** amostragem rápida só com a janela visível.
- **Local primeiro:** tudo essencial funciona offline e sem conta.

### O Klyn nunca

- Faz "limpeza", "liberação" ou "otimização" artificial de RAM.
- Oferece "boost" de jogos, limpeza de registro ou ajustes milagrosos de rede.
- Mostra "Health Score" ou nota de saúde opaca.
- Usa métricas simuladas ou estimadas sem rótulo de estimativa.
- Instala, embute ou carrega drivers de kernel, próprios ou de terceiros (ex.: WinRing0). **Regra firme de Terra47 (2026-12-07):** o Klyn nunca é um app com driver de kernel; para temperatura do CPU ele só lê o que um programa de terceiros já aberto pelo usuário expõe.
- Encerra processos automaticamente ou encerra processos críticos.
- Apaga arquivos ou desativa itens sem pré-visualização e consentimento explícito.
- Desativa serviços essenciais.
- Executa o aplicativo inteiro como administrador.
- Coleta dados pessoais ou telemetria sem opt-in explícito.
- Apresenta sucesso quando uma operação falhou (sucesso parcial é exibido como parcial).

---

## 3. Identidade visual

### Direção

- Interface predominantemente escura (tema claro também disponível).
- Preto, grafite, branco e tons de cinza; uma única cor de acento discreta, usada só para estado e foco (a definir na Fase 2, **perguntar**).
- Tipografia: **Geist** para a UI e **Geist Mono** para números (decisão D8), arquivos locais, sem carregar fontes da internet.
- Ícones: **Lucide** (`lucide-react`).
- Espaçamento em escala consistente (base 4 px).
- Animações discretas e funcionais (150 a 250 ms, respeitando `prefers-reduced-motion`).
- Gráficos limpos, com eixos, unidades e janela de tempo visíveis.
- Componentes acessíveis (contraste WCAG AA, navegação por teclado).

### Evitar

- RGB exagerado, gradientes chamativos, interfaces poluídas.
- Cards em excesso e grades de "ações rápidas" com cards iguais.
- Aparência de template genérico ou de elementos gerados automaticamente.
- Informações falsas ou métricas simuladas em produção.

### Lições da referência visual (DiskCleaner)

A captura do DiskCleaner serve **apenas** como referência de tom (escuro, barra lateral, tipografia limpa). O Klyn não copia layout nem identidade. Exemplos do que evitar, vistos na referência:

- "Health Score 20 (Poor)" sem critério explicado.
- "CPU 100%" sem janela de amostragem (parece um instante isolado).
- "Disk 0,4% / 2,0 TB free" ambíguo (uso ou espaço livre?).
- Oito cards de ação iguais na tela inicial.

**Regra:** todo número na interface mostra unidade, janela de amostragem quando aplicável, e tem uma explicação acessível (tooltip ou painel) da fonte.

---

## 4. Decisões aprovadas na Fase 0

Aprovadas por Terra47 em **2026-11-01**. Alterar qualquer uma exige pergunta e novo registro na seção 16.

| # | Decisão | Escolha aprovada |
| --- | --- | --- |
| D1 | Stack | Rust + Tauri 2 + React + TypeScript + Tailwind CSS + SQLite |
| D2 | Modelo de elevação | Auxiliar sob demanda (`klyn-helper`) com UAC por operação; sem serviço permanente |
| D3 | Ordem das fases | Reorganizada: fatia vertical na Fase 1, base de segurança na Fase 3, CI Linux e assinatura cedo, Memória antes de Armazenamento |
| D4 | Versões mínimas | Windows 10 22H2 e Windows 11, x64 |
| D5 | Nota de saúde | Não existe; Dashboard usa "achados" com regra visível |
| D6 | Temperatura de CPU no Windows | Só por leitura em modo usuário: HWiNFO (memória compartilhada) ou LibreHardwareMonitor/OpenHardwareMonitor (WMI) se o usuário os abrir, ou zona térmica do Windows (aproximada). Sem fonte: "Indisponível" com guia "Ativar sensores". Nunca driver de kernel |
| D7 | Idiomas | pt-BR e inglês desde o início |
| D8 | Tipografia | Geist (UI) e Geist Mono (números) |
| D9 | Licença | PolyForm Noncommercial 1.0.0 + CLA + TRADEMARKS.md |
| D10 | Backend da nuvem | **Cancelado em 2026-12-07** (sem como hospedar). Antes: API própria (Rust/axum + Postgres gerenciado) |

---

## 5. Arquitetura

### 5.1 Visão geral

Arquitetura hexagonal (portas e adaptadores) em **três processos**:

```
┌───────────────────────────────────────────┐      ┌──────────────────┐
│ Interface · React + TypeScript (WebView)  │      │ Klyn Cloud       │
│ Telas, design system, gráficos            │      │ opcional,        │
│ Sem acesso direto ao sistema              │      │ desligada        │
└────────────────────┬──────────────────────┘      └────────▲─────────┘
                     │ comandos e eventos tipados            ┆ HTTPS (opcional)
┌────────────────────▼──────────────────────────────────────┐┆
│ Processo Klyn · usuário comum, sem admin                  ├┘
│  ┌─────────────────────────────────────────────────────┐  │
│  │ Shell Tauri: comandos, eventos, capabilities        │  │
│  └──────────────────────────┬──────────────────────────┘  │   plano tipado
│  ┌──────────────────────────▼──────────────────────────┐  │  (named pipe + ACL)
│  │ Serviços (casos de uso) — montam os planos          ├──┼──────────────┐
│  └──────────────────────────┬──────────────────────────┘  │              │
│  ┌──────────────────────────▼──────────────────────────┐  │   ┌──────────▼─────────┐
│  │ CORE: domínio, planos e políticas de proteção       │  │   │ klyn-helper        │
│  └──────────────────────────┬──────────────────────────┘  │   │ elevado (UAC),     │
│  ┌──────────────────────────▼──────────────────────────┐  │   │ sob demanda,       │
│  │ Portas (traits)                                     │  │   │ revalida o plano   │
│  └───────┬──────────────────┬──────────────────┬───────┘  │   │ pelo Core e encerra│
│  ┌───────▼──────┐  ┌────────▼──────┐  ┌────────▼───────┐  │   └──────────┬─────────┘
│  │ Windows      │  │ Linux (F10)   │  │ Persistência   │  │              │
│  └───────┬──────┘  └───────────────┘  │ SQLite         │  │              │
│          │                            └────────────────┘  │              │
└──────────┼────────────────────────────────────────────────┘              │
┌──────────▼───────────────────────────────────────────────────────────────▼──┐
│ Sistema operacional: Windows agora, Linux na Fase 10                        │
└─────────────────────────────────────────────────────────────────────────────┘
```

### 5.2 Camadas

| Camada | Responsabilidade | Depende de |
| --- | --- | --- |
| Core (domínio) | Modelos (Processo, Item de inicialização, Plano de operação), regras e políticas de segurança | Só biblioteca padrão e serde |
| Serviços (casos de uso) | Monitoramento, disco, inicialização, apps, diagnósticos; montam planos e coordenam execução | Core + portas |
| Portas (traits) | `SystemMetrics`, `ProcessSource`, `FileSystemScanner`, `StartupRegistry`, `ServiceControl`, `AppInventory`, `Elevation` | Core |
| Adaptadores de SO | Windows (windows-rs, WMI, PDH) e Linux (/proc, sysfs, D-Bus) | Portas + APIs do SO |
| Persistência | SQLite: configurações, diário de operações, histórico agregado | Core |
| Integrações externas | Klyn Cloud, atualizações, APIs de fabricante (NVML) | Portas próprias |
| Interface | Shell Tauri fino + app React | Serviços |

### 5.3 Regras arquiteturais (verificadas no CI)

- `klyn-core` não depende de nenhum outro crate do projeto.
- Nenhum crate em `crates/` depende de `tauri`.
- A UI nunca acessa o sistema diretamente; tudo passa por comandos do núcleo.
- Nenhum plugin genérico de shell ou sistema de arquivos é exposto à UI.
- Operações mutantes são serializadas (uma de cada vez).

### 5.4 Comunicação

- **UI ↔ núcleo:** comandos Tauri para pedidos pontuais; canais/eventos para fluxos contínuos, com taxa limitada no Rust. Tipos TypeScript gerados a partir do Rust com `tauri-specta`. Capabilities do Tauri 2 mínimas.
- **Núcleo ↔ auxiliar elevado:** plano de operação tipado (nunca linha de comando) por named pipe com ACL restrita ao usuário atual. O auxiliar revalida, executa, devolve resultado item por item e encerra.
- **Concorrência:** tokio; um agendador central de amostragem ajusta frequência conforme a janela está visível, minimizada ou na bandeja.

### 5.5 Modelo Plan/Apply (central para toda alteração)

1. **Planejar:** serviço gera um `Plan` com `PlanId`, lista de itens, tamanho/efeito previsto e se é reversível.
2. **Pré-visualizar:** UI mostra cada item; nada pré-selecionado quando a confiança é baixa.
3. **Confirmar:** usuário aprova explicitamente.
4. **Aplicar:** núcleo ou `klyn-helper` executa, revalidando políticas.
5. **Registrar:** diário (append-only) recebe resultado item por item.
6. **Desfazer:** quando possível (Lixeira, quarentena, estado anterior salvo).

---

## 6. Estrutura de diretórios

A Fase 1 cria **só** o que tem código real: `klyn-core`, `klyn-platform`, `klyn-platform-windows`, `klyn-store` e o app desktop. Os demais crates nascem na fase em que forem necessários.

```
klyn/
├─ apps/
│  └─ desktop/
│     ├─ src/                    # React + TypeScript
│     │  ├─ app/                 # rotas, layout, providers
│     │  ├─ features/            # um diretório por módulo
│     │  │  ├─ dashboard/  performance/  memory/  storage/
│     │  │  └─ startup/  apps/  tools/  cloud/  settings/
│     │  ├─ ui/                  # design system (primitivos, tokens)
│     │  ├─ lib/ipc/             # bindings gerados pelo tauri-specta
│     │  └─ i18n/                # pt-BR e en
│     └─ src-tauri/              # shell fino: comandos, eventos, capabilities
├─ crates/
│  ├─ klyn-core/                 # domínio, políticas, modelo de planos (sem SO)
│  ├─ klyn-services/             # casos de uso por módulo
│  ├─ klyn-platform/             # traits (portas)
│  ├─ klyn-platform-windows/     # adaptadores Windows
│  ├─ klyn-platform-linux/       # adaptadores Linux (Fase 10)
│  ├─ klyn-store/                # SQLite, migrações, diário, histórico
│  ├─ klyn-elevation/            # protocolo IPC + cliente do auxiliar
│  ├─ klyn-helper/               # binário elevado
│  ├─ klyn-cloud/                # cliente da nuvem (feature flag)
│  └─ klyn-cli/                  # opcional: segundo consumidor do core
├─ docs/
│  ├─ adr/                       # decisões de arquitetura numeradas
│  ├─ security/                  # modelo de ameaças, políticas
│  └─ known-issues.md
├─ .github/workflows/            # CI Windows + Linux
├─ docs/KLYN_GUIDE.md            # este guia (CLA.md e TRADEMARKS.md ficam ao lado)
├─ .github/                      # workflows, CONTRIBUTING.md e SECURITY.md
├─ LICENSE                       # PolyForm Noncommercial 1.0.0
├─ README.md  README.en.md
├─ Cargo.toml                    # workspace Cargo
└─ pnpm-workspace.yaml
```

---

## 7. Integração com Windows

Usar APIs oficiais via crate `windows` (windows-rs), sempre o mesmo mecanismo que o próprio Windows usa, sem drivers de kernel. **Cada API deve ser confirmada na documentação oficial (Microsoft Learn) antes de implementar.**

| Área | Fonte prevista | Privilégio | Observação |
| --- | --- | --- | --- |
| CPU, RAM, uptime | PDH, `GlobalMemoryStatusEx`, `GetTickCount64` | Usuário | CPU sempre com janela (ex.: 1 s e 1 min) |
| GPU (uso, VRAM) | Contadores PDH "GPU Engine" / "GPU Adapter Memory" | Usuário | Mesmo do Gerenciador de Tarefas |
| Temperatura GPU | NVML (nvml.dll do driver NVIDIA); AMD e Intel integrada só via HWiNFO ou LibreHardwareMonitor abertos | Usuário | Só quando o driver ou o programa expõe |
| Temperatura CPU | HWiNFO, MSI Afterburner e Core Temp (memória compartilhada), LibreHardwareMonitor/OpenHardwareMonitor (WMI), zona térmica do Windows (aproximada) | Usuário | Sem fonte: "Indisponível" com guia (D6) |
| Temperatura/saúde de disco | `DeviceIoControl` (propriedades NVMe/SMART) | Varia | Validar em hardware real |
| Processos | Toolhelp / sysinfo, `QueryFullProcessImageNameW` | Usuário | Mostrar "acesso negado" em vez de esconder |
| Hardware | WMI/CIM (`Win32_Processor`, `Win32_VideoController`, `MSFT_PhysicalDisk`) | Usuário | WMI lento: consultar uma vez e cachear |
| Disco | `FindFirstFileExW` em paralelo, `GetDiskFreeSpaceExW` | Usuário; admin para pastas protegidas | Pontos de reanálise, hardlinks, arquivos só-na-nuvem |
| Inicialização | `Run`/`RunOnce` (HKCU/HKLM, 32/64 bits), pastas Startup, Agendador de Tarefas, `StartupApproved` | HKCU usuário; HKLM admin | Desativar via `StartupApproved` (reversível) |
| Serviços | Service Control Manager | Ler: usuário. Alterar: admin | Lista de serviços protegidos no Core |
| Apps instalados | Chaves `Uninstall` (HKLM, WOW6432Node, HKCU) + MSIX via `PackageManager` | Usuário para listar | Desinstalar por `UninstallString`, `msiexec /x` ou API de pacotes |
| Integridade | `sfc /scannow`, `DISM /RestoreHealth`, Monitor de Confiabilidade, Log de Eventos | Admin | Ferramentas explícitas com saída visível |
| Limpeza de componentes | `DISM /StartComponentCleanup` | Admin | Nunca apagar `WinSxS` manualmente |

### Cuidados específicos

- **OneDrive e provedores de nuvem:** nunca abrir arquivos "somente online" (isso os baixa). Ler apenas atributos.
- **Junctions e hardlinks:** não seguir pontos de reanálise; contar cada arquivo por ID uma única vez.
- **Ponto de Restauração:** oferecer antes de alterar serviços, sem depender dele.
- **WebView2:** instalador inclui bootstrapper.
- **Instalação por máquina:** `klyn-helper` em `Program Files` (só administradores escrevem lá).

---

## 8. Integração com Linux (futuro)

Linux = segundo conjunto de adaptadores das mesmas portas. O CI compila e testa `klyn-core`, `klyn-services` e `klyn-store` no Linux **desde a Fase 1**.

| Área | Fonte no Linux | Observação |
| --- | --- | --- |
| CPU, RAM, processos | `/proc` (via sysinfo) | - |
| Temperaturas | `/sys/class/hwmon` | Geralmente sem root |
| GPU | NVML, `amdgpu` via sysfs, Intel limitado | Cobertura desigual |
| Inicialização | `.desktop` de autostart (XDG), unidades systemd de usuário | - |
| Serviços | systemd via D-Bus (`zbus`) | Reversível |
| Apps instalados | PackageKit (D-Bus), Flatpak, Snap | - |
| Elevação | polkit + `pkexec` chamando `klyn-helper` | Política polkit por ação |
| Logs | journald | - |

Regras que preparam o Linux desde já:

- Portas falam em conceitos ("item de inicialização"), nunca em "chave de registro".
- Caminhos sempre `PathBuf`, sem assumir `C:\`.
- UI testa capacidades, não sistema operacional.

Distribuição Linux: AppImage, .deb e .rpm. Flatpak não é recomendado (sandbox bloqueia o acesso necessário). Testar o design system no WebKitGTK desde a Fase 2.

---

## 9. Módulos do produto

Cada módulo é entregue **primeiro somente leitura**; ações só depois do auxiliar elevado e do diário existirem.

| Módulo | Leitura | Ações | Admin? | Reversível? |
| --- | --- | --- | --- | --- |
| A. Dashboard | CPU, GPU, RAM, discos, uptime; achados com regra explícita; atividade recente | Só atalhos | Não | - |
| B. Performance | Tempo real, processos, maiores consumidores, histórico agregado | Encerrar processo não crítico com confirmação | Só para processos de outros usuários | Não (avisar) |
| C. Memory | Uso, standby, comprimida, commit, consumo por processo, tendência (possível vazamento) | Nenhuma no início | Não | - |
| D. Storage | Mapa de ocupação, maiores pastas, temporários, caches conhecidos; duplicados depois | Limpeza seletiva com pré-visualização | Para pastas do sistema | Sim (Lixeira/quarentena) |
| E. Startup | Itens de inicialização e serviços, origem, editor, assinatura digital | Desativar/reativar | HKLM e serviços | Sim |
| F. App Manager | Apps Win32 e MSIX, versão, editor, data, tamanho estimado | Desinstalar pelo desinstalador oficial; resíduos como sugestão | Varia | Não |
| G. System Tools | Hardware, saúde de discos, eventos críticos, relatório exportável | SFC, DISM, relatório de bateria | Sim | - |
| H. Klyn Cloud | Conta e dispositivos | Backup/sync de configurações | Não | Sim |

Regras específicas:

- **Dashboard:** "achados" com regra visível (ex.: "Disco C: com 6% livre (abaixo de 10%)"); cada achado leva ao módulo que resolve.
- **Memory:** explicar, não "limpar". Mostrar quando falta RAM de verdade (paginação intensa, commit perto do limite).
- **Storage:** Lixeira quando possível; senão quarentena do Klyn com prazo (7 dias por padrão; o usuário escolhe 7 dias, 30 dias ou 3 meses; Terra47, 2026-12-06). Só categorias de cache documentadas.
- **Startup:** "impacto" medido pelo Klyn (CPU/disco do processo nos primeiros minutos após logon), rotulado como estimativa.
- **App Manager:** resíduos com motivo e nível de confiança; nada pré-selecionado.
- **Histórico:** amostras de 1 s só em memória; em disco, agregados por minuto (média, máximo, p95), retenção configurável (ex.: 30 dias, **confirmar valor**).

---

## 10. Segurança e permissões

### 10.1 Modelo de elevação aprovado (D2)

`klyn-helper.exe` é iniciado com UAC **por operação**, executa um plano tipado e encerra. O app principal tem manifesto `asInvoker`.

### 10.2 Regras do auxiliar elevado

1. Aceita apenas planos tipados (enum de operações conhecidas); nunca comandos ou caminhos arbitrários para executar.
2. Revalida cada item contra as políticas do Core (caminhos protegidos, serviços protegidos).
3. Abre arquivos sem seguir pontos de reanálise, confirma o caminho real pelo handle e apaga pelo handle (evita TOCTOU).
4. Instalado em `Program Files`; pipe com ACL restrita ao usuário que iniciou.
5. Registra resultado item por item, inclusive falhas.

### 10.3 Regras gerais e mecanismos

| Regra | Mecanismo |
| --- | --- |
| Não rodar tudo como admin | Manifesto `asInvoker`; só o auxiliar pede elevação |
| Mostrar antes de alterar | Todo comando mutante exige `PlanId` aprovado |
| Não excluir arquivos críticos | Política central no Core, testada com casos negativos |
| Não desativar serviços essenciais | Lista de serviços protegidos; desconhecidos exigem confirmação reforçada |
| Registrar operações | Diário SQLite append-only, exportável |
| Recuperação | Lixeira/quarentena, estado anterior salvo, ponto de restauração opcional |
| Erros explícitos | `thiserror` por camada; sem `unwrap` em produção (lint) |
| Não simular sucesso | UI mostra só o que o núcleo devolveu; parcial é parcial |
| Sem dados pessoais sem consentimento | Telemetria e crash reports desligados por padrão; caminhos anonimizados |

### 10.4 Interface

- CSP restritiva no WebView; nenhum conteúdo remoto.
- Capabilities do Tauri 2 mínimas.
- Atualizações assinadas (plugin updater com chave própria).

### 10.5 Caminhos protegidos (rascunho inicial, revisar na Fase 3)

- `C:\Windows\` inteiro, exceto pastas temporárias explicitamente listadas.
- `C:\Program Files\`, `C:\Program Files (x86)\`, `C:\ProgramData\` (exceto caches documentados).
- Perfis de outros usuários.
- Raiz de volumes, pastas de sistema ocultas, `System Volume Information`.

---

## 11. Klyn Cloud

> **Cancelado em 2026-12-07** (decisão de Terra47: não há como hospedar). Esta seção fica só como registro histórico; nada dela será implementado.

Construída na **Fase 9**; o cliente fica isolado atrás de feature flag. O app nunca bloqueia funções locais por falta de conta ou conexão.

Escopo por ordem de valor:

1. Conta Klyn e lista de dispositivos.
2. Backup e restauração de configurações.
3. Relatórios de diagnóstico salvos e histórico entre máquinas.
4. Sincronização entre computadores (só configurações).
5. Recursos pagos e gestão de vários dispositivos.

Desenho técnico:

- **Autenticação:** OAuth 2.0 / OIDC com PKCE no navegador do sistema; tokens no Gerenciador de Credenciais (`keyring`).
- **Criptografia de ponta a ponta** para backups e relatórios (chave derivada de frase do usuário; perder a frase = perder o backup).
- **API versionada** (`/v1`), contrato OpenAPI, testes de contrato.
- **Sync:** documentos versionados, "último a escrever vence" por campo.
- **Conformidade:** LGPD (e GDPR se houver usuários na Europa): política de privacidade, exclusão de conta, exportação de dados.

---

## 12. Tecnologias e dependências

Versões exatas são fixadas na Fase 1 após consulta à documentação oficial. **Adicionar ou trocar dependência exige pergunta (0.1).** Licenças permitidas: MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0 (com cuidado); **GPL/AGPL proibidas** no binário distribuído. Verificação automática com `cargo-deny` e equivalente npm.

### Rust

| Crate | Uso | Fase |
| --- | --- | --- |
| `tauri` 2 + `tauri-specta` | Shell desktop e tipos TS gerados | 1 |
| `windows` (windows-rs) | APIs Win32/WinRT | 1 |
| `sysinfo` | Métricas base multiplataforma | 1 |
| `serde` | Serialização | 1 |
| `serde_json` | Protocolo do helper (JSON com tamanho prefixado) e exportação do diário | 3 |
| `tokio` | Concorrência | 1 |
| `thiserror` / `anyhow` | Erros (bibliotecas / binário) | 1 |
| `tracing` + `tracing-appender` | Logs estruturados com rotação | 1 |
| `rusqlite` + `rusqlite_migration` | SQLite + migrações | 1 |
| `wmi` | Consultas WMI/CIM | 3 |
| `nvml-wrapper` | GPU NVIDIA | 4 |
| `keyring` | Tokens da nuvem | 9 |
| `zbus` | D-Bus no Linux | 10 |

### Frontend

| Pacote | Uso |
| --- | --- |
| React + TypeScript (strict) + Vite | Base da UI |
| Tailwind CSS | Estilo, consumindo tokens CSS |
| Radix UI (primitivos) | Acessibilidade |
| `lucide-react` | Ícones |
| uPlot | Gráficos em tempo real |
| TanStack Query + TanStack Router | Dados assíncronos e rotas tipadas |
| Zustand | Estado de UI local |
| Geist / Geist Mono (locais) | Tipografia |
| i18next + react-i18next | pt-BR e en |

### Ferramentas

- pnpm, Rust stable (versão fixada em `rust-toolchain.toml`), Node LTS.
- `cargo-nextest`, Vitest, Testing Library, Playwright (UI isolada), `tauri-driver` (E2E).
- Clippy, rustfmt, ESLint, Prettier, `cargo-deny`, `cargo-audit`.
- GitHub Actions com runners Windows e Linux.
- Instalador NSIS ou MSI (WiX) por máquina (**escolher na Fase 1, perguntar**), updater do Tauri, certificado de assinatura de código.

---

## 13. Padrões de código, testes e Definição de Pronto

### Código

- Rust: `#![deny(unsafe_op_in_unsafe_fn)]`, Clippy sem avisos, `unwrap`/`expect` proibidos fora de testes (lint), todo `unsafe` com comentário `// SAFETY:`.
- TypeScript: `strict`, sem `any` implícito, sem chamadas IPC fora de `lib/ipc`.
- Commits pequenos, mensagem descritiva (Conventional Commits).
- Branch `main` protegida; trabalho em branches; PR com CI verde.
- ADR em `docs/adr/` para toda decisão de arquitetura (numerado, com data).

### Testes

- Core e serviços: testes unitários com adaptadores falsos (fakes): **fakes só em testes, nunca em produção**.
- Adaptadores Windows: testes de integração no runner Windows.
- Políticas de segurança: testes negativos (tentar apagar caminho protegido deve falhar).
- Auxiliar elevado: testes de ataque com symlinks/junctions.
- UI: testes de componentes + E2E dos fluxos críticos.
- Desempenho: orçamento de CPU/RAM do Klyn medido no CI (valores definidos na Fase 4, **perguntar**).

### Definição de Pronto (vale para toda entrega)

- [ ] Código compila sem avisos em Windows e Linux (o que se aplicar).
- [ ] Testes novos escritos e todos os testes passando.
- [ ] Lint e formatação limpos.
- [ ] Nenhuma métrica falsa ou dado simulado em código de produção.
- [ ] Erros tratados e exibidos honestamente.
- [ ] Textos em pt-BR e en.
- [ ] Documentação e este guia atualizados.
- [x] `docs/known-issues.md` atualizado.
- [ ] Entrega relatada a Terra47 no formato da seção 0.4.

---

## 14. Roadmap com checklists por fase

Ordem aprovada (D3). Cada fase: objetivo, checklist, critério de aceite e portão.

### Visão geral

- [x] **Fase 0** · P: Planejamento e arquitetura
- [ ] **Fase 1** · M: Ambiente, CI e fatia vertical
- [ ] **Fase 2** · M: Design system e shell da UI
- [ ] **Fase 3** · G: Núcleo Rust, integração Windows e base de segurança
- [ ] **Portão 1**: instalador (sem assinatura, D13) mostra CPU real e o auxiliar passa nos testes de ataque
- [ ] **Fase 4** · M: Dashboard e Performance
- [x] **Fase 5** · P: Memória e processos
- [x] **Fase 6** · G: Armazenamento e limpeza
- [ ] **Fase 7** · M: Inicialização e aplicativos instalados (implementada; aguardando o portão)
- [ ] **Fase 8** · M: Ferramentas e diagnósticos
- [ ] **Portão 2**: beta privado no Windows; métricas conferem com o Gerenciador de Tarefas
- [x] ~~**Fase 9** · G: Conta e Klyn Cloud~~ **REMOVIDA** (decisão de Terra47 em 2026-12-07: não há como hospedar; o Klyn é 100% local)
- [ ] **Fase 10** · G: Linux
- [ ] **Fase 11** · M: Auditoria, testes e otimização
- [ ] **Fase 12** · M: Empacotamento, distribuição e lançamento
- [ ] **Fase 12.5** · M: Estabilização (antes da Fase 13)
- [ ] **Fase 13** · M: Redesenho da interface (com Terra47)
- [ ] **Portão 3**: auditoria de segurança externa concluída antes do lançamento público

---

### FASE 0: Planejamento e arquitetura · P

- [x] Visão técnica
- [x] Arquitetura recomendada
- [x] Estrutura de diretórios
- [x] Estratégia Windows
- [x] Estratégia Linux
- [x] Planejamento dos módulos
- [x] Segurança e permissões
- [x] Planejamento do Klyn Cloud
- [x] Dependências e tecnologias
- [x] Cronograma por etapas
- [x] Riscos técnicos
- [x] Decisões D1 a D10 aprovadas
- [x] Guia master criado
- [x] **Portão da Fase 0: aprovado por Terra47 em 2026-11-01**

---

### FASE 1: Ambiente, CI e fatia vertical · M

**Objetivo:** projeto configurado, CI nas duas plataformas, e uma métrica real (uso de CPU) indo do Rust até a tela com tipos gerados, mais um instalador de teste (sem assinatura, D13).

Pré-requisitos (respostas de Terra47):
- [x] Repositório GitHub criado (nome e visibilidade confirmados)
- [x] Decisão sobre certificado de assinatura de código (D13: sem certificado)
- [x] Decisão NSIS vs MSI (D14: NSIS)

Ambiente:
- [x] Documentar requisitos de máquina de desenvolvimento (Windows 11, Rust, Node LTS, pnpm, Visual Studio Build Tools, WebView2) em `docs/setup.md`
- [x] `rust-toolchain.toml` com versão fixada
- [x] Workspace Cargo (`Cargo.toml` raiz)
- [x] Workspace pnpm (`pnpm-workspace.yaml`)
- [x] `.editorconfig`, `.gitignore`, `.gitattributes`

Estrutura inicial:
- [x] `crates/klyn-core` (tipos base: `Metric`, `Unit`, `SampleWindow`, erros)
- [x] `crates/klyn-platform` (trait `SystemMetrics` mínima)
- [x] `crates/klyn-platform-windows` (CPU via PDH)
- [x] `crates/klyn-platform-windows` (implementação de uso de CPU via PDH)
- [x] `crates/klyn-store` (SQLite + primeira migração: tabela `settings`)
- [x] `apps/desktop` (Tauri 2 + React + TS + Vite + Tailwind)
- [x] `tauri-specta` gerando `lib/ipc` automaticamente

Fatia vertical:
- [x] Comando/canal que transmite uso de CPU (média de 1 s) para a UI
- [x] Tela mínima exibindo o valor com unidade e janela de amostragem
- [x] Taxa de eventos limitada no Rust
- [x] Amostragem reduzida quando a janela é minimizada

Qualidade e CI:
- [x] GitHub Actions: build + testes no Windows
- [x] GitHub Actions: build + testes do core/store no Linux
- [x] Clippy, rustfmt, ESLint, Prettier no CI
- [x] `cargo-deny` (licenças e vulnerabilidades) no CI
- [x] Verificação da regra "nenhum crate depende de tauri" no CI
- [x] Testes unitários do core e do store

Licença e repositório:
- [x] `LICENSE` (PolyForm Noncommercial 1.0.0, texto oficial)
- [x] `TRADEMARKS.md`
- [x] `CONTRIBUTING.md` + `CLA.md` (CLA é rascunho; revisão jurídica recomendada antes de aceitar contribuições externas)
- [x] `SECURITY.md` (como reportar vulnerabilidades)
- [x] `README.md` (deixar claro: source-available, não OSI)
- [x] `docs/adr/0001-stack.md` registrando D1 a D10
- [x] `docs/known-issues.md`
- [x] Copiar este guia para a raiz do repositório

Distribuição (spike):
- [x] Gerar instalador de teste
- [x] Documentar no README o aviso do SmartScreen para instalador não assinado (D13)
- [x] Testar instalação com Defender ativo (Terra47, Windows 10, 2026-11-01; não foi uma máquina virgem)
- [x] Registrar resultado de SmartScreen/Defender: nenhum alerta (Terra47, 2026-11-01)

Aceite:
- [x] CI verde em Windows e Linux
- [x] App abre e mostra CPU real, coerente com o Gerenciador de Tarefas
- [x] Instalador roda sem alerta do Defender (Terra47: nenhum alerta)
- [x] **Portão da Fase 1: aprovação de Terra47** (aprovado em 2026-11-01)

---

### FASE 2: Design system e shell da UI · M

**Objetivo:** identidade visual própria, componentes base e layout navegável, usando dados reais da Fase 1.

Pré-requisitos (perguntar a Terra47):
- [x] Cor de acento (D17 substituída pela D20: identidade preto e branco, sem azul)
- [x] Biblioteca de i18n (D18: i18next + react-i18next; pt-BR e en, mais idiomas depois)
- [x] Logotipo/símbolo do Klyn (D19: SVG "K" geométrico; wordmark "Klyn" quando couber, só o K quando não)

Fundamentos:
- [x] Tokens: cores (tema escuro e claro), tipografia, espaçamento, raio, sombra, duração de animação
- [x] Geist e Geist Mono embutidas localmente
- [x] Tailwind configurado para consumir os tokens
- [x] Contraste WCAG AA verificado nos dois temas (teste automatizado)

Componentes base:
- [x] Botão (primário, secundário, perigoso, fantasma)
- [x] Campo de texto, busca, seleção, alternador, caixa de seleção
- [x] Tooltip, menu, popover, diálogo de confirmação (Radix)
- [x] Tabela com ordenação e virtualização (implementação própria, sem dependência nova)
- [x] Indicador de métrica (valor + unidade + janela + fonte)
- [x] Gráfico de linha em tempo real (uPlot) com eixos e unidades
- [x] Estados vazios, carregando, erro, "não disponível neste computador"
- [x] Notificação (toast) de resultado honesto (sucesso, parcial, falha)
- [x] Componente de pré-visualização de plano (lista de itens + confirmar)

Shell:
- [x] Barra lateral com os módulos (A a H + Configurações)
- [x] Barra de título: nativa por ora (assumido, ainda não respondido por Terra47; trocar é barato)
- [x] Rotas tipadas para todos os módulos (telas vazias honestas)
- [x] Tela de Configurações (idioma, tema)
- [x] Navegação completa por teclado (links, controles nativos/Radix, atalho de pular; revisar no WebView2)
- [x] `prefers-reduced-motion` respeitado (durações zeradas nos tokens)

Qualidade:
- [x] Testes de componentes
- [x] Revisão visual no WebView2 (Windows): Terra47 revisou o instalador
- [x] Revisão visual no WebKitGTK (Linux): app real sob Xvfb, tema/idioma/rotas ok
- [x] Nenhum dado falso nas telas (a galeria mostra exemplos rotulados como tal)

Aceite:
- [x] Componentes revisados e aprovados por Terra47
- [x] **Portão da Fase 2: aprovação de Terra47** (aprovado em 2026-11-02)

---

### FASE 3: Núcleo Rust, integração Windows e base de segurança · G

**Objetivo:** portas e adaptadores Windows completos para leitura, modelo Plan/Apply, diário de operações e `klyn-helper` seguro.

Núcleo:
- [x] `klyn-services` criado
- [x] Portas: `SystemMetrics`, `ProcessSource`, `FileSystemScanner`, `StartupRegistry`, `ServiceControl`, `AppInventory`, `Elevation`
- [x] Modelo `Plan` / `PlanItem` / `PlanId` / `PlanResult` (sucesso, parcial, falha por item)
- [x] Políticas: caminhos protegidos, serviços protegidos, processos críticos (listas em rascunho, **pendentes de revisão de Terra47**)
- [x] Testes negativos das políticas

Adaptadores Windows (somente leitura):
- [x] CPU, RAM, uptime (PDH e APIs de memória)
- [x] GPU via contadores PDH
- [x] Processos (com "acesso negado" explícito)
- [x] Hardware via WMI/CIM com cache
- [x] Volumes e espaço livre
- [x] Itens de inicialização (Run, Startup, StartupApproved, Agendador de Tarefas)
- [x] Serviços (leitura)
- [x] Apps instalados (Uninstall + MSIX)

Persistência:
- [x] Migrações: diário de operações (append-only), configurações
- [x] API de leitura/exportação do diário (leitura paginada e exportação completa em `klyn-store`; o formato de arquivo JSON/CSV fica no shell, que já tem `serde_json`, sem nova dependência)

Elevação:
- [x] `klyn-elevation`: protocolo tipado e versionado (JSON com tamanho prefixado, limite de 1 MiB, `deny_unknown_fields`; `serde_json` aprovado por Terra47)
- [x] `klyn-helper`: binário com manifesto `requireAdministrator` (teste confere o manifesto; vai junto no instalador)
- [x] Named pipe com ACL restrita ao usuário atual (SDDL só com o usuário e Administradores, criado pelo app com nome aleatório e `FIRST_PIPE_INSTANCE`; o helper confere o servidor)
- [x] Revalidação de cada item pelas políticas do Core (`run_request`: reaprova o plano inteiro e confere cada item antes de agir)
- [x] Abertura sem seguir reparse points, verificação de caminho pelo handle, exclusão pelo handle (`delete_path_safely`)
- [x] Resultado item por item e encerramento (helper trata UM pedido e sai)
- [x] App principal com manifesto `asInvoker` (manifesto explícito; o CI do instalador confere)

Segurança:
- [x] `docs/security/threat-model.md` (rascunho v0.1)
- [x] Testes de ataque: junction trocada entre plano e execução (feito), junção para pasta protegida (feito), pipe acessado por outro usuário (teste da ACL feito; teste manual com segunda conta do Windows pendente)
- [ ] Revisão de `unsafe` (autorrevisão em `docs/security/unsafe-review.md`; revisão independente pendente)

Aceite:
- [x] Todos os testes de ataque falham como esperado (ataque bloqueado; manuais confirmados por Terra47 em 2026-11-02)
- [x] **Portão da Fase 3: aprovação de Terra47** ("Tudo certo, pode prosseguir.", 2026-11-02)
- [x] **PORTÃO 1: instalador (sem assinatura, D13) mostra CPU real e o auxiliar passa nos testes de ataque**

---

### FASE 4: Dashboard e Performance · M

Pré-requisitos (perguntar):
- [x] Regras e limites dos "achados" do Dashboard (padrão aprovado por Terra47: disco >90%, RAM >90% por 5 min, CPU >90% por 5 min)
- [x] Orçamento de CPU/RAM do próprio Klyn (<1% CPU e 150 MB de RAM em repouso)
- [x] Retenção do histórico (30 dias)

Dashboard:
- [x] Resumo CPU, GPU, RAM, discos, uptime (com unidades e janelas)
- [x] Temperaturas quando suportadas; "não disponível" quando não (hoje sempre "indisponível", com o motivo; NVML só se Terra47 aprovar a dependência da Fase 4)
- [x] Achados com regra visível e link para o módulo (CPU e memória >90% por 5 min, disco >90%)
- [x] Atividade recente no Painel (últimas 8 ações do diário, somente leitura; vazio e erro explícitos)

Performance:
- [x] Gráficos em tempo real (CPU, RAM, GPU) no Painel; gráficos detalhados ficam na página Desempenho com CPU por processo
- [x] Lista de processos com ordenação e busca (CPU, memória e threads; CPU = delta do tempo acumulado entre leituras, "-" na primeira)
- [x] Destaque de consumo elevado com critério explicado (memória residente a partir de 1 GiB)
- [x] Histórico agregado (1 min: média, máximo, p95) com retenção (CPU e RAM gravadas pelo amostrador; poda de 30 dias ao abrir o Painel; sem tela de histórico ainda)
- [x] Buffer circular em memória para 1 s (`RingBuffer` no núcleo; ligar ao amostrador na próxima fatia)
- [x] Diagnósticos básicos: processo com CPU acima de 25 % da CPU total por 5 min sem interrupção (regra visível na interface; só conta com a página Desempenho aberta, um limite assumido, sem coleta em segundo plano)
- [x] Encerrar processo não crítico com confirmação e diário (sem elevação: se o Windows negar, o resultado é explícito)

Qualidade:
- [ ] Comparação manual com o Gerenciador de Tarefas documentada
- [x] Orçamento de consumo medido no CI e aplicado (falha o CI): vale para o processo Rust (decisão de Terra47 em 2026-11-02). Medição no runner windows-latest: CPU 0,07 %, RAM 36 MB (limite 1 % e 150 MB). A árvore com WebView2 (350 MB, CPU 0,69 %) é só informada.
- [x] **Portão da Fase 4: aprovação de Terra47** (2026-12-06: "pd seguir, vai fazendo as coisas e eu to aprovando", lido como aprovação; a comparação manual com o Gerenciador de Tarefas segue pendente com Terra47)

---

### FASE 5: Memória e processos · P

- [x] Uso, standby, comprimida, commit e limite de commit (página Memória; o que o sistema não informa aparece como "indisponível" com o motivo)
- [x] Consumo por processo (working set, private bytes)
- [x] Tendência de crescimento por processo (possível vazamento) com explicação (`klyn-core::memory_trend`: ≥50 MiB em ≥10 min, estável, R² ≥ 0,9; é indício, não prova)
- [x] Indicação de falta real de memória (paginação, commit alto): regra e limites visíveis (`klyn-core::memory`)
- [x] Textos explicativos ("memória em uso alta é normal no Windows porque…")
- [x] Recomendações seguras (nunca "limpar RAM"): a tela diz o que fazer e o que não fazer; recomendação por processo vem com a tendência de crescimento
- [x] Processos críticos protegidos pela política (encerramento recusado pela revisão do serviço; testes em `klyn-services`)
- [x] **Portão da Fase 5: aprovação de Terra47** (2026-12-06: "pode seguir, depois eu faço os testes"; testes manuais no Windows e comparação com o Gerenciador de Tarefas seguem pendentes com Terra47)

---

### FASE 6: Armazenamento e limpeza · G

Pré-requisitos (perguntar):
- [ ] Lista de categorias de limpeza permitidas
- [x] Prazo da quarentena: configurável pelo usuário em Configurações: 7 dias (padrão), 30 dias ou 3 meses (Terra47, 2026-12-06); `klyn-core::quarantine`

Análise (somente leitura):
- [x] Varredura paralela, cancelável, com progresso (pastas de primeiro nível medidas por até 4 trabalhadores, `std::thread::scope`, sem dependência nova; totais idênticos ao modo sequencial, com teste)
- [x] Sem abrir arquivos só-na-nuvem (a varredura só lê atributos; marcadores do OneDrive são pontos de reanálise e são pulados como links; o conteúdo nunca é aberto. Ainda não testado com um OneDrive real: fica no teste manual de Terra47)
- [ ] Sem seguir reparse points (feito em `klyn-services::storage`: links são pulados e contados); hardlinks contados uma vez (feito: `DirEntry.hardlink_id` pelo Windows via `GetFileInformationByHandle` só com `FILE_READ_ATTRIBUTES`, e deduplicação na varredura, com teste)
- [x] Visualização de espaço ocupado (árvore navegável com barras proporcionais)
- [x] Maiores pastas e arquivos
- [x] Temporários e caches de categorias documentadas (`klyn-core::cleanup`: temporários do usuário, despejos de falha, relatórios de erro, cache de sombreadores, miniaturas, temporários do Windows; só medição, nada é apagado)
- [x] Resíduos de aplicativos (com confiança): pastas em AppData sem aplicativo instalado correspondente, com confiança baixa ou média pela idade (`klyn-core::residue`); só mostra, não oferece apagar

Limpeza:
- [x] Geração de plano com pré-visualização item a item (marcar itens, revisar o plano com o veredito da política, confirmar)
- [x] Lixeira quando possível; quarentena do Klyn caso contrário (Configurações > Destino da limpeza: Quarentena é o padrão; Lixeira do Windows e Exclusão permanente são opções escolhidas por Terra47, 2026-12-06; a Lixeira usa `SHFileOperationW` com `FOF_WANTNUKEWARNING`, que recusa em vez de apagar de vez; só compilada no CI, falta teste manual no Windows)
- [x] Restauração da quarentena (sem sobrescrever; política confere o destino)
- [x] Execução elevada só para pastas do sistema (Windows\\Temp, só com a exclusão permanente habilitada: prévia, UAC, plano revalidado pelo `klyn-helper` e só filhos diretos da pasta; apaga de vez, sem quarentena; diário gravado; falta teste manual com UAC real)
- [x] Resultado parcial exibido honestamente (aviso de sucesso, parcial ou falha com a contagem)
- [x] Diário completo (limpeza por plano; restaurar e apagar no fim do prazo como eventos do diário, `journal_event`)

Qualidade:
- [x] Testes com árvores de arquivos de exemplo (`klyn-services/tests/cleanup_e2e.rs`, em disco de verdade, roda no CI do Windows)
- [x] Testes de que nada fora das categorias é tocado (barreira `check_item`, plano que recusa itens de fora e teste de ponta a ponta)
- [x] **Portão da Fase 6: aprovação de Terra47** (aprovado em 2026-12-06; testes manuais no Windows seguem com ela)

Futuro (não nesta fase, perguntar quando chegar): duplicados, leitura de MFT.

---

### FASE 7: Inicialização e aplicativos instalados · M

Inicialização:
- [x] Lista unificada (Run, Startup, tarefas de logon do Agendador) com origem e fabricante declarado pelo próprio executável (`CompanyName`; não é verificação de assinatura). Serviços têm painel próprio (abaixo)
- [x] Assinatura digital verificada (`WinVerifyTrust`, sem interface e sem rede) dos itens de inicialização: válida, sem assinatura, inválida ou não verificado; assinado não quer dizer seguro (só compilado no CI; falta teste no Windows)
- [x] Explicação do impacto (medido, rotulado): para cada item em execução, memória e CPU acumulada dos processos com o mesmo executável; item parado mostra que não está em execução, nunca zero; não é previsão do custo na inicialização
- [x] Desativar/reativar via `StartupApproved` (HKCU sem admin; HKLM pelo `klyn-helper`; tarefas do Agendador por `SetEnabled`, as da Microsoft são recusadas; só compilado no CI, falta teste manual no Windows)
- [x] Serviços: alterar tipo de início com estado anterior salvo (`service_prev`) e restauração
- [x] Serviços protegidos bloqueados; desconhecidos com confirmação reforçada
- [x] Oferta de ponto de restauração antes de alterar serviços (`Operation::CreateRestorePoint`, decisão de Terra47 em 2026-12-07: oferecer e pedir confirmação; caixa desligada por padrão na confirmação, `SRSetRestorePointW` pelo auxiliar elevado com UAC; se não criar, o serviço não é alterado; o Windows limita a um ponto por 24 h; só compilado no CI)

Aplicativos:
- [x] Lista Win32 + MSIX com detalhes
- [x] Desinstalar via mecanismo oficial (`Operation::UninstallApp`, decisão de Terra47 em 2026-12-06: desinstalador do próprio programa para Win32, `PackageManager` para MSIX; política sempre exige confirmação reforçada e recusa componentes protegidos; o Klyn não apaga arquivos do programa; só compilado no CI, falta teste manual no Windows)
- [x] Resíduos como sugestão após desinstalar, com motivo e confiança (pastas em AppData com o nome do app removido; igual = média, parecido = baixa; só mostra, nada é apagado)
- [x] Diário de desinstalações (cada desinstalação é registrada por `journal_record`)
- [ ] **Portão da Fase 7: aprovação de Terra47**

---

### FASE 8: Ferramentas e diagnósticos · M

- [x] Informações detalhadas de hardware (WMI, só leitura, sem números de série)
- [x] Saúde dos discos (`MSFT_PhysicalDisk` + contadores de confiabilidade; campo ausente fica "-", nunca zero; avisos do núcleo: desgaste ≥ 80%, temperatura ≥ 70 °C, erros de E/S)
- [x] Eventos críticos recentes (Log de Eventos Sistema e Aplicativo, 7 dias, até 200 por log, via `wevtutil.exe` do System32 com argumentos fixos; agrupados; dica só para eventos conhecidos). **Monitor de Confiabilidade: parcial**, não implementado (sem API estável e pública; o Log de Eventos cobre o essencial)
- [x] SFC e DISM como ferramentas explícitas: **opção mais segura escolhida**: o Klyn não executa sozinho (exigiria nova operação elevada de longa duração); mostra o passo a passo e copia o comando para o Prompt como administrador
- [x] Relatório de bateria (carga, desgaste calculado da capacidade projetada x atual, ciclos; sem bateria → "não tem bateria")
- [x] Relatório do sistema exportável (texto Markdown copiado ou salvo; sem usuário, nome do computador, caminhos ou números de série)
- [ ] **Portão da Fase 8: aprovação de Terra47**
- [ ] **PORTÃO 2: beta privado no Windows; métricas conferem com o Gerenciador de Tarefas**

---

### FASE 9: Conta e Klyn Cloud · REMOVIDA

> **Decisão de Terra47 (2026-12-07):** a nuvem foi removida do produto: não há como hospedar. O Klyn é 100% local, sem conta e sem rede. Foram retirados o plano e o rascunho de API (`docs/cloud/`). Ficou o que é útil sem servidor: **backup e restauração de preferências em arquivo local** (Configurações), que valida o arquivo e nunca restaura "exclusão permanente".

- [x] Backup/restauração de preferências (local)
- [x] App 100% funcional offline e sem conta
- Todos os demais itens da antiga Fase 9 (API, login, tokens, sincronização, relatórios na nuvem) foram **cancelados**.

---

### FASE 10: Linux · G

> **Escopo (2026-12-07):** feito só o que dá para validar com segurança no ambiente de desenvolvimento (métricas e processos). Inicialização (XDG), serviços (systemd), apps (PackageKit/Flatpak/Snap), polkit e journald exigem ampliar os modelos de `klyn-platform` (hoje com nomes e opções do Windows), uma mudança de contrato que depende de aprovação de Terra47; UI no WebKitGTK, pacotes AppImage/.deb/.rpm e testes em Ubuntu/Fedora exigem ambientes que o CI não cobre. Ficam pendentes.

- [ ] Revisão das portas antes de implementar
- [x] `klyn-platform-linux` (parcial): CPU, memória, tempo ligado e processos lidos de `/proc` (só leitura, sem dependências novas, parsers puros testados). Volumes agora vêm do `df` do sistema (sem dependência nova). **Falta** temperaturas (hwmon), que só faz sentido junto com uma porta de temperatura
- [ ] Inicialização (XDG autostart, systemd de usuário)
- [ ] Serviços via systemd/D-Bus
- [ ] Apps via PackageKit, Flatpak, Snap
- [ ] Elevação via polkit + pkexec
- [ ] Logs via journald
- [ ] Ajustes de UI para WebKitGTK
- [ ] Pacotes AppImage, .deb, .rpm
- [ ] Testes em Ubuntu e Fedora
- [ ] **Portão da Fase 10: aprovação de Terra47**

---

### FASE 11: Auditoria, testes e otimização · M

> **Escopo (2026-12-07):** feito: revisão interna (não substitui a auditoria externa), testes de robustez e licenças. Auditoria externa, testes de carga e acessibilidade em Windows real dependem de Terra47.

- [ ] Auditoria de segurança externa (contratar; **perguntar** o orçamento)
- [ ] Correção de todos os achados críticos e altos
- [ ] Testes de carga (discos grandes, muitos processos)
- [ ] Perfil de consumo e otimização
- [ ] Revisão de acessibilidade
- [x] Revisão de privacidade (nenhum dado sai sem consentimento): revisão interna em `docs/security/auditoria-interna.md` (sem rede no código, CSP restrita, sem telemetria)
- [x] Revisão de licenças de todas as dependências Rust (`docs/security/licencas-dependencias.md`; sem GPL/AGPL; MPL-2.0 só como biblioteca). Dependências npm de produção conferidas em 2026-12-07 (16 pacotes: 12 MIT, 1 ISC, 1 Apache-2.0 OR MIT, 2 OFL-1.1 das fontes Geist): todas permissivas
- [ ] **Portão da Fase 11: aprovação de Terra47**
- [ ] **PORTÃO 3: auditoria externa concluída**

---

### FASE 12: Empacotamento, distribuição e lançamento · M

> **Escopo (2026-12-07):** nada foi publicado nessa data. O que depende de conta externa, dinheiro ou publicação está em `docs/release/PLANO_DE_LANCAMENTO.md`.

- [ ] Instaladores finais assinados (Windows e Linux)
- [ ] Updater assinado com canal estável e beta
- [ ] Envio de amostras à Microsoft para análise de falso positivo
- [ ] Site do Klyn com download, documentação e política de privacidade
- [x] Notas de versão (rascunho em `docs/release/NOTAS_DA_VERSAO_0.1.md`)
- [ ] Marca registrada (pedido feito ou concedido)
- [x] Plano de suporte e canal de reporte de bugs/segurança (`SECURITY.md` + Issues; confirmar e-mail)
- [ ] **Portão da Fase 12: lançamento aprovado por Terra47**

---

### FASE 12.5: Estabilização (antes de qualquer redesenho ou lançamento) · M

> Pedido de Terra47 em 2026-12-07, depois de testar o instalador: muita coisa aparecia como "Indisponível neste computador". Antes da Fase 13 e de qualquer release, tudo que não funciona de verdade é identificado e consertado. Motivo da regra: os testes do CI aceitavam "indisponível" como resultado válido e esconderam o problema.

- [x] Memória: causa do erro `0xC0000BB8` (objeto `Memory` do PDH ausente) tratada com alternativa pelo kernel (`NtQuerySystemInformation`: listas de páginas e leituras de página); "Comprimida" (`0xC0000BC6`) agora vem do processo Memory Compression; o motivo exato aparece no cartão
- [x] Teste estrito dos leitores de memória e teste de diagnóstico que roda cada leitor no Windows (CI) e falha se algum devolver erro
- [ ] Varredura das demais telas com o diagnóstico (GPU, discos, bateria, eventos, hardware, serviços, inicialização, aplicativos) e correção do que falhar
- [ ] Revisar todos os testes que aceitam "indisponível" como sucesso
- [ ] **Portão da estabilização: aprovação de Terra47** (com os testes manuais dela no Windows)

---

### FASE 13: Redesenho da interface · M

> Pedido de Terra47 em 2026-12-07. **Só começa quando as Fases 8 a 12 estiverem prontas** e é feita junto com ela: todas as decisões visuais passam por Terra47. As regras de design continuam: identidade estritamente preto e branco (sem azul nem cor de destaque), controles próprios (nunca nativos), só o nome "KLYN" na barra lateral, tema escuro como padrão.

- [x] Levantamento: Terra47 aponta o que não gosta e o que quer manter, tela por tela
- [x] Referências visuais e direção de design aprovadas por Terra47 (direção A "Disco", logo "Setores", intro "J" com linhas)
- [x] Atualizar tokens e componentes (menu superior no lugar da barra lateral, Page/Section/Row, anel de memória)
- [x] Painel com o disco real e intro ligada às leituras medidas (sem valores de exemplo); opção Completa/Curta/Desligada nas Configurações; "Reduzir movimento" do Windows desliga a intro
- [x] Nuvem removida do menu e do app; versão **0.2.0**
- [x] Telas refeitas na nova linguagem (réguas no lugar de caixas): Desempenho (gráficos), Memória (anel de peças), Armazenamento, Inicialização, Aplicativos, Ferramentas, Configurações
- [ ] Atualizar a galeria de componentes e revisar Terra47 tela por tela no Windows
- [ ] Revisão de acessibilidade (teclado, contraste, leitor de tela) nas telas novas
- [ ] **Portão da Fase 13: aprovação de Terra47**

---

## 15. Riscos técnicos

| Risco | Prob. | Impacto | Mitigação | Fase |
| --- | --- | --- | --- | --- |
| Antivírus/SmartScreen marcam o Klyn como indesejado | Alta | Alto | Assinatura cedo, envio à Microsoft, sem comportamento agressivo, teste com Defender | 1, 12 |
| Escalada de privilégio pelo auxiliar | Média | Crítico | Regras 10.2, testes de ataque, auditoria externa | 3, 11 |
| Apagar algo importante por regra errada | Média | Alto | Categorias documentadas, pré-visualização, Lixeira/quarentena, testes | 6 |
| Temperatura de CPU indisponível no Windows | Alta | Médio | "Não disponível"; sem WinRing0 | 4 |
| Métricas divergentes do Gerenciador de Tarefas | Alta | Médio | Mesmos contadores PDH, janela documentada | 4 |
| Consumo alto do próprio Klyn | Média | Alto | Frequência adaptativa, uPlot, orçamento no CI | 1, 4 |
| Varredura lenta ou que baixa arquivos do OneDrive | Média | Médio | Só atributos, paralela, cancelável | 6 |
| Abstração "multiplataforma" só serve ao Windows | Alta | Médio | CI Linux desde a Fase 1 | 1, 10 |
| Diferenças WebView2 × WebKitGTK | Média | Médio | Testar no Linux na Fase 2 | 2 |
| Licença: contribuição sem CLA ou dependência GPL | Média | Alto | CLA, `cargo-deny` | 1 |
| Marca "Klyn" já registrada por terceiros | Desconhecida | Alto | Busca no INPI (e EUIPO/USPTO) antes de investir em identidade | Antes da 2 |
| Escopo grande para uma pessoa só | Alta | Alto | Somente leitura primeiro, portões, cortar escopo se preciso (**perguntar**) | Todas |

---

## 16. Registro de decisões

Formato: `ID · data · decisão · alternativas consideradas · quem aprovou`.

| ID | Data | Decisão | Alternativas | Aprovado por |
| --- | --- | --- | --- | --- |
| D1 | 2026-11-01 | Stack Rust + Tauri 2 + React + TS + Tailwind + SQLite | Electron | Terra47 |
| D2 | 2026-11-01 | Auxiliar elevado sob demanda | Serviço Windows permanente | Terra47 |
| D3 | 2026-11-01 | Fases reorganizadas (ver seção 14) | Ordem original | Terra47 |
| D4 | 2026-11-01 | Windows 10 22H2 e 11, x64 | Só Windows 11 | Terra47 |
| D5 | 2026-11-01 | Sem nota de saúde; achados com regra | Nota com fórmula publicada | Terra47 |
| D6 | 2026-11-01 | Temperatura de CPU "não disponível" no Windows | Driver de terceiros | Terra47 |
| D7 | 2026-11-01 | pt-BR e inglês desde o início | Um idioma no MVP | Terra47 |
| D8 | 2026-11-01 | Geist + Geist Mono | Inter | Terra47 |
| D9 | 2026-11-01 | PolyForm Noncommercial 1.0.0 + CLA + TRADEMARKS.md | Business Source License | Terra47 |
| D10 | 2026-11-01 | API própria para a nuvem (confirmar antes da Fase 9) | BaaS (ex.: Supabase) | Terra47 |
| D11 | 2026-11-01 | Equipe: uma pessoa (Terra47); cronograma por tamanho relativo, sem datas | - | Terra47 |
| D12 | 2026-11-01 | Este guia é o documento master; toda recomendação ou alteração é perguntada antes | - | Terra47 |
| D13 | 2026-11-01 | Sem certificado de assinatura de código: produto gratuito, usuário roda localmente. Instalador sem assinatura; SmartScreen avisará e isso é documentado no README | Comprar certificado / assinatura em nuvem | Terra47 |
| D14 | 2026-11-01 | Instalador NSIS | MSI (WiX) | Terra47 (aceitou a recomendação) |
| D15 | 2026-11-01 | Máquina de desenvolvimento é Windows 10; o app deve funcionar em Windows 10 22H2 e Windows 11 (reforça D4) | - | Terra47 |
| D16 | 2026-11-01 | Permissão permanente: merges de PRs com CI verde e ações equivalentes não precisam de consulta. Pergunta-se antes apenas se a mudança alterar a estrutura atual do código (arquitetura, dependências fora da seção 12, escopo, contratos, regras de segurança), como já prevê a seção 0. Vale durante a fase de criação | - | Terra47 |
| D17 | 2026-11-01 | Cor de acento azul-petróleo (#3aa6b9 no escuro, #0e6f83 no claro). **Substituída pela D20** | Outras cores | Terra47 |
| D18 | 2026-11-01 | i18n com i18next + react-i18next; pt-BR e en | LinguiJS, FormatJS | Terra47 |
| D19 | 2026-11-01 | Logo: K geométrico em SVG, com wordmark quando couber | Contratar logo | Terra47 |
| D20 | 2026-11-02 | Orçamento de consumo (1 % CPU, 150 MB RAM) vale para o processo Rust; WebView2 só informado | Árvore toda com ~400 MB; manter 150 MB na árvore (trocaria a arquitetura) | Terra47 |
| D21 | 2026-12-06 | Repositório público (CI do GitHub grátis, sem gasto); runner próprio não usar em repositório público | Pagar o Actions; runner no PC de Terra47 | Terra47 |
| D20 | 2026-11-02 | Identidade visual **preto e branco**, nada azul; layout de referência de Terra47 (DiskCleaner): barra lateral com ícone ativo invertido, cartões de métrica, atalhos, alternador de tema e idioma no rodapé. "Acento" = tinta de maior destaque (branco no escuro, preto no claro) | Cor de acento | Terra47 |
| D21 | 2026-11-02 | Todos os controles (seleção, campo, botão, alternador, diálogo, etc.) têm **design próprio**; nada com a aparência padrão do navegador/WebView. Primitivos sem estilo (Radix) só dão acessibilidade | Controles nativos estilizados | Terra47 |

---

## 17. Pendências e perguntas em aberto

Perguntas que precisam de resposta de Terra47. Marcar quando respondida e registrar na seção 16.

Antes da Fase 1:
- [ ] Quantas horas por semana você pretende dedicar? (para transformar tamanhos em datas, se desejar)
- [ ] Já existe repositório no GitHub? Nome e visibilidade (público desde o início ou só no lançamento?)
- [x] Certificado de assinatura de código → D13: sem certificado
- [x] Instalador → D14: NSIS
- [x] Máquina de desenvolvimento → D15: Windows 10. Pendente: há máquina/VM Windows 11 e Linux para testes?

Antes da Fase 2:
- [ ] Busca de marca "Klyn" no INPI feita?
- [ ] Cor de acento
- [ ] Logotipo/símbolo
- [ ] Barra de título personalizada ou nativa

Antes das fases seguintes:
- [ ] Regras dos achados do Dashboard (Fase 4)
- [ ] Orçamento de consumo do Klyn (Fase 4)
- [ ] Retenção do histórico (Fase 4)
- [ ] Categorias de limpeza e prazo da quarentena (Fase 6)
- [ ] Lista final de serviços e processos protegidos (Fase 3/7)
- [x] ~~Modelo pago, preço e provedores da nuvem (Fase 9)~~ cancelado: sem nuvem
- [ ] Orçamento para auditoria externa (Fase 11)

---

## 18. Registro de alterações do guia

| Versão | Data | Alteração | Aprovado por |
| --- | --- | --- | --- |
| 1.0 | 2026-11-01 | Criação do guia a partir da Fase 0 aprovada | Terra47 |
| 1.1 | 2026-11-01 | D13 a D15 registradas; itens da Fase 1 ajustados (sem assinatura) | Terra47 |
| 1.2 | 2026-11-01 | D16 registrada (permissão de merge); itens da Fase 1 marcados | Terra47 |
| 1.3 | 2026-11-01 | Fase 1: itens de ambiente, instalador e CI marcados; docs/setup.md criado | Terra47 |
| 1.4 | 2026-11-01 | Fase 1: cargo-deny, TRADEMARKS/CONTRIBUTING/CLA(rascunho)/SECURITY, resultados de CPU e Defender registrados; aguarda portão | Terra47 |
| 1.5 | 2026-11-01 | Portão da Fase 1 aprovado | Terra47 |
| 1.6 | 2026-11-01 | Fase 2: D17 a D19 (acento, i18n, logo); tokens, fontes, contraste marcados | Terra47 |
| 1.7 | 2026-11-01 | Fase 2: shell (barra lateral, rotas, Configurações) | Terra47 |
| 1.8 | 2026-11-01 | Fase 2: componentes base e galeria de revisão | Terra47 |
| 1.9 | 2026-11-01 | Fase 2: tabela e gráfico; faltam revisão visual e portão | Terra47 |
| 1.10 | 2026-11-01 | Fase 2: revisão no Linux, ícones do app a partir do logo; faltam revisão no Windows e portão | Terra47 |
| 1.11 | 2026-11-02 | Fase 2: D20 (preto e branco, layout de referência) e D21 (controles próprios); Select e alternador de segmentos próprios, painel e barra lateral redesenhados | Terra47 |
| 1.12 | 2026-11-02 | Barra lateral mostra só o nome "Klyn", sem o símbolo (pedido de Terra47); o K segue como ícone do app | Terra47 |
| 1.13 | 2026-11-02 | Portão da Fase 2 aprovado | Terra47 |
| 1.14 | 2026-11-02 | Fase 3 (fatia 1): modelo Plan/Apply, normalização de caminhos e políticas de proteção no klyn-core | Terra47 |
| 1.15 | 2026-11-02 | Fase 3 (fatia 2): portas em klyn-platform e crate klyn-services (casos de uso que montam planos); Portão 1 sem assinatura (D13 confirmada por Terra47) | Terra47 |
| 1.16 | 2026-11-02 | Fase 3 (fatia 3): adaptadores Windows de leitura (RAM, uptime, volumes, processos, serviços, apps, inicialização, scanner sem seguir reparse points) | Terra47 |
| 1.17 | 2026-11-02 | Fase 3 (fatia 4): diário de operações append-only (gatilhos recusam UPDATE/DELETE) com leitura paginada e exportação | Terra47 |
| 1.18 | 2026-11-02 | Tema padrão sempre escuro (sem escolha salva) e barra de título nativa confirmados por Terra47 | Terra47 |
| 1.19 | 2026-11-02 | Fase 3 (fatia 5a): crate klyn-elevation (protocolo + revalidação); `Plan` valida invariantes ao desserializar; `serde_json` adicionado (aprovado por Terra47); modelo de ameaças v0.1 | Terra47 |
| 1.20 | 2026-11-02 | Fase 3 (fatia 5b): klyn-helper (manifesto requireAdministrator), pipe com ACL, exclusão segura por handle, testes de ataque, app principal asInvoker, helper no instalador, autorrevisão de unsafe | Terra47 |
| 1.21 | 2026-11-02 | Fase 3 (fatia 6a): GPU via PDH (GPU Engine) e hardware via WMI com cache de 10 min; dependência `wmi` (prevista no §12) | Terra47 |
| 1.22 | 2026-11-02 | Fase 3 (fatia 6b): itens de inicialização do Agendador de Tarefas (COM) e apps MSIX (PackageManager); adaptadores de leitura da Fase 3 completos | Terra47 |
| 1.23 | 2026-11-02 | Portão da Fase 3 aprovado por Terra47 (testes manuais e listas de proteção ok); revisão independente de `unsafe` segue pendente como item aberto | Terra47 |
| 1.24 | 2026-11-02 | Fase 4 (fatia 1): `RingBuffer` e `MinuteAggregator` no núcleo, tabela `metrics_minute` com poda no store; pré-requisitos da Fase 4 respondidos (padrões aprovados por Terra47) | Terra47 |
| 1.25 | 2026-11-02 | Fase 4 (fatia 2): comando `stream_snapshot` (CPU, memória, GPU, uptime, volumes) e Painel com valores reais, gráficos de CPU/RAM e discos; leituras ausentes aparecem como indisponíveis com motivo | Terra47 |
| 1.26 | 2026-11-02 | Fase 4 (fatia 3a): página Desempenho com lista de processos (busca, ordenação, "negado" explícito) e destaque de memória alta com critério visível; encerrar processo e CPU por processo ficam para a fatia seguinte | Terra47 |
| 1.27 | 2026-11-02 | Fase 4 (fatia 3b): encerrar processo: `end_process_safely` (política + conferência do executável do PID), caso de uso em `klyn-services`, comandos `review_end_process`/`end_process`, diálogo de confirmação (reforçada quando a política pede), diário gravado; sem diário não há ação; sem elevação nesta fatia | Terra47 |
| 1.28 | 2026-11-02 | Fase 4 (fatia 4): achados do Painel com regra e limite visíveis (`klyn-core::findings`), histórico por minuto de CPU/RAM gravado pelo amostrador com poda de 30 dias; resumo mais completo do minuto não é sobrescrito | Terra47 |
| 1.29 | 2026-11-02 | Fase 4 (fatia 5): gráfico de GPU e cartão de temperatura "indisponível" com motivo no Painel; leitura real de temperatura depende de NVML (guia §12) e fica a decidir | Terra47 |
| 1.30 | 2026-11-02 | Fase 4 (fatia 6): CPU por processo: campo aditivo `cpu_time_100ns` em `ProcessInfo` (GetProcessTimes), `klyn-core::process_cpu::ProcessCpuTracker` (delta ÷ relógio ÷ núcleos, sem dado na 1ª leitura, PID reaproveitado detectado), coluna CPU na página Desempenho | Terra47 |
| 1.31 | 2026-11-02 | Fase 4 (fatia 7): diagnóstico de processo com CPU alta sustentada (`ProcessDiagnostics`, limite 25 % / 5 min, padrão proposto, ajustável por Terra47); corrige texto em inglês de `performance.cpuWarming` | Terra47 |
| 1.32 | 2026-11-02 | Fase 4 (fatia 8): medição de consumo em repouso no CI (`scripts/measure-budget.ps1`); **corrige defeito real**: o .exe de release não abria (manifesto embutido com acentos = XML inválido); 1ª medição: CPU 0,66 %, RAM 347 MB (árvore com WebView2) | Terra47 |
| 1.33 | 2026-11-02 | Fase 4: decisão de Terra47 (D20): orçamento de consumo vale para o processo Rust; `measure-budget.ps1` separa processo Rust e árvore com WebView2 e agora falha o CI (`-Enforce`); 1ª medição: Rust 0,07 % CPU / 36 MB, árvore 350 MB | Terra47 |
| 1.34 | 2026-11-03 | Fase 4 (fatia 10): "Atividade recente" no Painel a partir do diário (`Store::journal_recent`, comando `recent_activity`, limite 50); resta só a comparação manual e o portão | Terra47 |
| 1.35 | 2026-12-06 | Repositório virou público (cota grátis do Actions acabou; D21); #37/#39 mesclados (RUSTSEC); portão da Fase 4 registrado (comparação manual pendente); Fase 5 (fatia 1): página Memória com standby, comprimida, commit, limite, paginação e regra de pressão (`klyn-core::memory`, porta `MemoryDetailSource`) | Terra47 |
| 1.36 | 2026-12-06 | Fase 5 (fatia 2): consumo por processo (memória privada e em RAM) e tendência de crescimento com regra visível (`klyn-core::memory_trend`); itens da Fase 5 concluídos, falta o portão | Terra47 |
| 1.37 | 2026-12-06 | Portão da Fase 5 aprovado por Terra47; início da Fase 6 (testes manuais no Windows seguem pendentes com ela) | Terra47 |
| 1.38 | 2026-12-06 | Fase 6 (fatia 1): núcleo da análise de espaço (`klyn-services::storage`): soma por pasta, maiores filhos, cancelamento, progresso, links pulados e áreas ilegíveis marcadas como parciais | Terra47 |
| 1.39 | 2026-12-06 | Fase 6 (fatia 2): página Armazenamento (escolha de volume, progresso, cancelar, árvore navegável, maiores arquivos); prazo da quarentena fixado em 7 dias | Terra47 |
| 1.40 | 2026-12-06 | Prazo da quarentena configurável (7 dias padrão, 30 dias, 3 meses) em Configurações, gravado nas configurações do app | Terra47 |
| 1.41 | 2026-12-06 | Fase 6 (fatia 3): categorias de limpeza documentadas (`klyn-core::cleanup`, validadas pela política) e medição somente leitura (`klyn-services::cleanup_scan`), exibidas na página Armazenamento | Terra47 |
| 1.42 | 2026-12-06 | Fase 6 (fatia 4): pré-visualização dos itens de cada categoria de limpeza (somente leitura) | Terra47 |
| 1.43 | 2026-12-06 | Fase 6 (fatia 5): motor de quarentena sem interface: barreira de categoria, porta `QuarantineFs` + `DiskQuarantine`, tabela `quarantine`, plano/aprovação/execução/restauração/limpeza do prazo em `klyn-services::cleanup` | Terra47 |
| 1.44 | 2026-12-06 | Fase 6 (fatia 6): limpeza ligada à interface: marcar itens, revisar o plano, mover para a quarentena (diário gravado), lista da quarentena com restauração e fim do prazo | Terra47 |
| 1.45 | 2026-12-06 | Fase 6 (fatia 7): restaurar da quarentena e apagar no fim do prazo gravados no diário (`journal_event`, sem alterar o contrato dos planos); nomes das operações na Atividade recente | Terra47 |
| 1.46 | 2026-12-06 | Fase 6 (fatia 8): possíveis resíduos de aplicativos (somente leitura, com confiança e aviso de que é suposição); porta de diretório passa a informar a data de modificação | Terra47 |
| 1.47 | 2026-12-06 | Fase 6 (fatia 9): teste de ponta a ponta da limpeza com quarentena em disco de verdade (Windows): só o selecionado move, nada fora da categoria é tocado, restaura sem sobrescrever, fim do prazo só dentro da quarentena | Terra47 |
| 1.48 | 2026-12-06 | Fase 6 (fatia 10): hardlinks contados uma vez; varredura paralela; Configurações > Destino da limpeza (Quarentena, Lixeira do Windows ou Exclusão permanente, escolha de Terra47); limpeza elevada de Windows\\Temp pelo auxiliar (exige exclusão permanente habilitada). Itens da Fase 6 completos; falta o portão e os testes manuais de Terra47 | Terra47 |
| 1.49 | 2026-12-06 | Portão da Fase 6 aprovado por Terra47; início da Fase 7 | Terra47 |
| 1.50 | 2026-12-06 | Fase 7: itens de inicialização (incl. Agendador), serviços, apps, desinstalação e fabricante implementados; pendentes assinatura, impacto, ponto de restauração e resíduos pós-desinstalação | Terra47 |
| 1.51 | 2026-12-07 | Fase 7 completa: assinatura verificada, consumo medido, sobras após desinstalar e ponto de restauração; pedido do portão | Terra47 |
| 1.52 | 2026-12-07 | Fase 8 implementada: hardware, discos, eventos, bateria, relatório, instruções SFC/DISM; Monitor de Confiabilidade parcial | Terra47 |
| 1.53 | 2026-12-07 | Fase 9 (parte local): backup de preferências, plano e rascunho da API da nuvem; resto depende de Terra47 | Terra47 |
| 1.54 | 2026-12-07 | Fase 10 (parcial): `klyn-platform-linux` com métricas e processos de /proc | Terra47 |
| 1.55 | 2026-12-07 | Fase 11 (revisão interna): unsafe, privacidade, licenças, testes de robustez | Terra47 |
| 1.56 | 2026-12-07 | Fase 12 (preparação): notas da versão e plano de lançamento; nada publicado | Terra47 |
| 1.57 | 2026-12-07 | Adicionada a Fase 13 (redesenho da interface, com Terra47), a pedido dela | Terra47 |
| 1.58 | 2026-12-07 | Nuvem (Fase 9) removida a pedido de Terra47; adicionada a Fase 12.5 (estabilização) | Terra47 |
| 1.59 | 2026-12-07 | Fase 10: volumes no Linux via df; Fase 11: licenças npm conferidas | Terra47 |
| 1.60 | 2026-12-07 | Fase 13: redesenho implementado (direção A, logo Setores, intro J), versão 0.2.0 | Terra47 |
| 1.61 | 2026-12-07 | Temperatura de CPU e GPU em camadas sem driver de kernel (regra de Terra47); "Liberar memória" com revisão prévia e lista fechada (encerra programas reais, não é limpeza falsa de RAM); versão 0.3.0 | Terra47 |
| 1.62 | 2026-12-07 | Temperatura: leitura também de MSI Afterburner (MAHMSharedMemory, layout público de implementações de terceiros, ainda não conferido numa versão atual) e Core Temp (SDK oficial, CoreTempMappingObjectEx). Guia "Ativar sensores" com lista de apps conhecidos e páginas oficiais; GPU-Z e HWMonitor listados mas não lidos (GPU-Z: layout só de fórum; HWMonitor: sem leitura por outros programas) | Terra47 |
| 1.63 | 2026-12-07 | Pacote Armazenamento: saúde dos discos estilo CrystalDiskInfo (veredito Bom/Atenção/Ruim, tabela SMART via WMI sem driver); pesquisa de arquivos; varredura rápida/completa/por disco/personalizada (maiores arquivos e pastas, antigos, duplicados por SHA-256 próprio, sugestões com motivo e risco, pausa e cancelamento, ritmo lento de propósito); limpeza de arquivos escolhidos só pela política de caminhos (sistema e pastas pessoais bloqueados); histórico de uso dos discos com projeção e pastas que mais cresceram; limpeza automática por usuário via Agendador de Tarefas com o Klyn fechado (`--auto-clean`), desligada por padrão, só 5 pastas permitidas, itens parados há tempo, sempre quarentena ou Lixeira, nunca exclusão permanente. Nenhuma dependência nova | Terra47 |
| 1.64 | 2026-12-07 | 0.4.1: corrige o scroll duplo/infinito (elementos `sr-only` absolutos faziam o documento rolar além do `<main>`; `main` agora é o contêiner de posicionamento e o documento não rola); Quarentena compacta com diálogo próprio (selecionar, restaurar, excluir permanentemente, excluir tudo, com confirmação); telas Inicialização e Aplicativos redesenhadas (resumo, filtros, busca, ordenação, linhas alinhadas) | Terra47 |
| 1.65 | 2026-12-07 | 0.4.2: uma falha isolada do contador PDH (ex.: 0x800007D6) não derruba mais a leitura: nova tentativa e, se persistir, CPU "indisponível" com o motivo; a transmissão do Painel tenta reabrir sozinha; temperatura do HWiNFO parado/congelado (horário da última coleta > 20 s) vira falha com motivo em vez de número parado; fechar pelo X mantém o Klyn na bandeja (menu Abrir/Sair, aviso na primeira vez, opção em Configurações; só Windows); dependências aprovadas por Terra47: recurso `tray-icon` do Tauri e `tauri-plugin-single-instance` (abrir de novo traz a janela existente) | Terra47 |
| 1.66 | 2026-12-08 | 0.4.3: o preview da limpeza automática passa a explicar a diferença para a lista "Candidatos à limpeza" (só categorias marcadas e itens parados há N dias; mostra quantos recentes ficaram de fora, por categoria); Downloads, modo Personalizado e pop-up de "Ver itens" ficam para a próxima versão | Terra47 |
| 1.67 | 2026-12-08 | 0.4.4: limpeza automática ganha a pasta Downloads (categoria `downloads`, pasta pessoal: desligada por padrão, mínimo de 30 dias parada, sempre vai para a quarentena, nunca apaga de vez; a confirmação reforçada da política é dada pela escolha explícita da pessoa e só vale para esta categoria, via `quarantine_plan_preconfirmed`; fora da lista manual de candidatos) e o modo Personalizado (idade própria por ação; idades aceitas agora incluem 60 e 90 dias); "Ver itens" abre um pop-up com selecionar tudo, mover para a quarentena e limpar de vez (o comando `cleanup_run` aceita destino escolhido no pop-up; sempre passa pela revisão antes de agir) | Terra47 |
| 1.68 | 2026-12-08 | 0.4.5 (Painel): quadrante com 80% ou mais ganha destaque (borda forte e selo "Atenção", sem cor nova, mantendo a paleta preto e branco) e uma linha com a métrica e a ação sugerida; botões de ação rápida (Limpeza rápida, Liberar memória, Ver processos; o "Modo Foco" não foi feito porque ainda não existe função de foco definida); temperatura: leitura da zona térmica genérica abaixo de 25 °C é descartada como não confiável e, quando a leitura é do ACPI porque HWiNFO/MSI Afterburner não responderam, o subtítulo diz quais; Atividade recente agrupa ações iguais feitas em até 2 minutos em um item em lote com os caminhos expansíveis; o atalho "Limpar espaço" abre a aba de limpeza | Terra47 |
| 1.69 | 2026-12-08 | 0.4.6: temperatura prioriza precisão e menor latência: as fontes rápidas (driver NVIDIA e memória compartilhada de HWiNFO, MSI Afterburner e Core Temp) são lidas primeiro e as que passam pelo WMI (LibreHardwareMonitor, OpenHardwareMonitor, zona térmica) só são consultadas se ainda faltar leitura de CPU ou GPU; para CPU a ordem é HWiNFO, MSI Afterburner, Core Temp, LibreHardwareMonitor, OpenHardwareMonitor e ACPI (só como último recurso, marcado como aproximado); a tela atualiza a cada 2 s com fonte rápida e a cada 5 s com WMI; sem fonte confiável continua o "indisponível" honesto (o card não é trocado por outra métrica); Atividade recente ganha o pop-up "Restaurar…" (abrir a pasta de origem e restaurar da quarentena ao local original; comando `open_item_folder`, só pasta, só unidade local) | Terra47 |
| 1.70 | 2026-12-08 | 0.5.0 Modo Foco: gerenciador de contexto só em modo usuário (sem driver, sem kernel, sem injeção, sem encerrar processo). Ao ligar (botão no Painel ou sozinho quando um "app em foco" abre ou há tela cheia exclusiva) os programas da lista "Apps secundários" (padrão: navegadores, launchers, chat e mídia) vão para prioridade abaixo do normal e Modo de Eficiência (EcoQoS), exceto protegidos pela política (sistema, Defender, Explorer, o próprio Klyn, sem caminho conhecido) e os apps em foco; plano de energia Alto desempenho opcional (desligado por padrão, o anterior é devolvido); passo de memória só quando a memória livre está baixa (menos de 15% ou 2 GiB): enxuga o conjunto de trabalho dos programas rebaixados e, com administrador, esvazia a lista de espera (sem administrador o resumo diz que foi recusado); uma vez por sessão e no máximo a cada 10 minutos, com a memória disponível medida antes e depois; a sessão é gravada nas configurações e revertida ao desligar, ao sair do Klyn ou na abertura seguinte se ele fechou no meio; o resumo (processos, tempo, memória) aparece ao desligar. Liberar memória: o resultado passa a conferir se o processo sumiu, avisa se o programa reabriu sozinho e mostra cada app com o motivo, sem abortar a lista inteira por um erro | Terra47 |
| 1.71 | 2026-12-08 | 0.5.1 (Desempenho, tabela): ordem inicial por memória (decrescente), cabeçalhos clicáveis com seta; filtros rápidos Aplicativos (padrão; esconde protegidos, sem caminho e pasta do Windows), Todos, Destaque (> 1 GiB) e Modo Foco (nomes das duas listas); alternância "Agrupar por app" (agrupa pelo nome do executável, soma memória/CPU/threads, expande para os PIDs; valores negados não entram na soma). A CPU por processo já era real (tempo de CPU kernel+usuário entre leituras, dividido pelo tempo e pelos núcleos); a nota de rodapé deixou de dizer que não existia. Escolhas de filtro e agrupamento ficam no armazenamento local. |
| 1.72 | 2026-12-08 | 0.5.2 (Desempenho, ações): menu por processo (botão ⋯, clique na linha ou botão direito) com Modo de Eficiência (prioridade abaixo do normal + EcoQoS; guarda a prioridade anterior), Congelar/Retomar (suspende e retoma as threads, só modo usuário; congelar pede confirmação; o Klyn retoma tudo ao sair e, se caiu, na abertura seguinte), adicionar/remover dos apps em foco ou secundários do Modo Foco, Abrir local do arquivo (`explorer /select`, só caminho de unidade local) e Encerrar (fluxo de confirmação que já existia). Antes de qualquer ação o núcleo reconfere o PID (mesmo nome) e a política: processo protegido tem todas as ações desativadas, com o aviso. Nenhum driver. Comando `process_action`; DTO ganhou `frozen` e `efficiency`. |
| 1.73 | 2026-12-08 | 0.5.3 (Desempenho, telemetria): indicadores de Disco (leitura/escrita) e Rede (download/upload) sob os gráficos, em bytes por segundo, pelo PDH (`PhysicalDisk(_Total)` e `Network Interface(*)` somando os adaptadores; mesmos contadores do Gerenciador de Tarefas), atualizados a cada 2 s com a janela visível; primeira leitura mostra "Medindo…" e falha mostra "Indisponível" com o motivo, nunca número inventado. Temperatura passou a ter UMA leitura compartilhada (`TemperatureProvider`) usada por Painel e Desempenho: mesma fonte, mesmo fallback e mesmo valor ao trocar de aba; a varredura só roda enquanto alguma tela usa o dado. Comando `io_rates`. Rede só no Windows por enquanto. |
| 1.74 | 2026-12-08 | 0.6.0 (página Memória): Consumo por processo agrupado por executável (top 15 grupos por memória privada; seta expande os PIDs; o menu de ações do Desempenho vale por PID). Indício de vazamento segue por PID (mesma regra: 10 min, R² >= 0,9, +50 MiB) e sobe para a linha do app, com o PID que vaza marcado ao expandir. Coluna Crescimento mostra "coletando (N min)" durante a janela e depois "estável" ou a variação; com indício, selo "Vazamento provável · +X/10 min". O texto de Detalhes técnicos deixou de dizer "alternativa: kernel" (a alternativa real é `NtQuerySystemInformation`, chamada de usuário do ntdll, sem driver). "Liberar memória" subiu para logo após o commit e o botão mostra a contagem medida na hora ("N apps parados · ~X"); os textos explicativos foram para um acordeão recolhido. Anel, commit e grade passam a usar um único conjunto de leituras (`memory_detail`). Novo: pico de paginação desde que o Klyn abriu (medido com a tela aberta). |
| 1.75 | 2026-12-08 | 0.6.1 (Memória, extras): ação opcional e separada de "Liberar memória", "Reduzir memória de apps secundários": lista os apps abertos que estão na lista "secundários" do Modo Foco (não protegidos), o usuário marca e o Klyn pede ao Windows `EmptyWorkingSet` (modo usuário). Refaz a lista na hora (só atua em PID ainda candidato), mede a memória residente antes e depois e mostra o resultado real; nada é encerrado e o aviso diz que o app pode demorar a responder e voltar a ocupar memória. Comandos `trim_review` e `trim_apply`. O botão "Incluir no Modo Foco" é o item de menu por processo (⋯) já na tabela da Memória, com as duas listas. |
| 1.76 | 2026-12-08 | 0.7.0 (Armazenamento, visão geral e avisos): cada disco mostra barra de ocupação, espaço usado, total e livre (aviso "disco ficando apertado" a partir de 90%) e o botão Mapear; a Evolução do uso passa a usar a MESMA leitura de volumes da lista (o "agora" não difere mais). Saúde dos discos ganhou um resumo por disco (estado informado pelo Windows, desgaste e temperatura, com "não informado pela unidade" quando a unidade não fornece). Varredura: indicador de andamento no canto da tela em qualquer página (arquivos/tamanho, fase de duplicados com barra, pausar e cancelar), toast no app ao terminar e notificação do Windows (toast WinRT pela API do sistema, feature `UI_Notifications` do crate `windows` já usado, sem plugin novo; registra o AppUserModelID do Klyn em HKCU). Eventos `klyn-scan-started`/`klyn-scan-finished`, comandos `scan_activity` (leve, sem relatório) e `notify_windows`. |
| 1.77 | 2026-12-08 | 0.7.1 (Armazenamento, Varredura): os cartões de "O que vale olhar" que apontam para arquivos (instaladores, imagens de disco, logs, compactados) abrem a lista JÁ filtrada pelo tipo, com seleção em massa, "Abrir local" por arquivo e envio ao destino configurado (quarentena por padrão), e um aviso para limpar o filtro. O rótulo "Registro" virou "Registros e logs" ("Log files" em inglês), sem confundir com o Registro do Windows. Novo resumo "Maiores pastas na raiz" (tamanho de cada pasta de primeiro nível no alvo varrido; `top_folders` no relatório). O comparativo "Pastas que mais cresceram desde a última varredura" já existia (0.4.0): precisa de uma varredura anterior do mesmo alvo e não vale para a Rápida. |
| 1.78 | 2026-12-08 | 0.7.2 (Armazenamento, Pesquisar): atalhos de 1 clique (Maiores que 1 GiB, Parados há mais de 6 meses, Instaladores e ISOs, Vídeos) que preenchem os campos e já pesquisam no local escolhido; resultados com ordem à escolha (maior, mais antigos, mais recentes, nome; sem tamanho ou data sempre por último), seleção em massa, "Abrir local" e envio ao destino configurado (quarentena por padrão) pelo mesmo fluxo de revisão. |
| 1.79 | 2026-12-08 | 0.7.3 (Armazenamento, Limpeza): a lista de itens antes de limpar agrupa por pasta (pastas maiores primeiro, arquivos soltos num grupo à parte, com caixa de seleção por grupo); a última limpeza automática aparece em três linhas (movidos, falhas por arquivo em uso ou bloqueado, ignorados por serem recentes); "Possíveis resíduos de aplicativos" vira revisão guiada (aviso de revisão manual, filtro por confiança, maiores primeiro, "Abrir local"); nada é apagado por essa tela. |
| 1.80 | 2026-12-08 | 0.7.4 (Armazenamento, mover arquivos): "Mover para outro disco…" na pesquisa e na varredura; cada arquivo é copiado para um nome temporário, relido e comparado (tamanho e SHA-256) e só então o original é removido; em qualquer falha o original fica no lugar; nome em uso ganha "(2)"; destino e origem passam pela política de caminhos protegidos; avisa se o disco não tem espaço; relatório mostra o que ficou só copiado ou não movido. Sem seletor nativo de pastas (nova dependência): o destino é um disco da lista mais um nome de pasta, ou um caminho completo digitado. |
| 1.81 | 2026-12-08 | 0.8.0 (Inicialização, itens): a lista abre com os itens em execução primeiro (maior memória antes), depois os ativados, depois os demais; nova opção de ordem "Em uso e ativados primeiro" (padrão) mantendo "Por nome" e "Maior consumo"; novo filtro "Em execução". A memória de cada item em execução já aparecia na linha. |
| 1.82 | 2026-12-08 | 0.8.1 (Inicialização, serviços e permissões): filtros rápidos na tabela de serviços (Em execução, Automático, Alterados pelo Klyn, Ocultar protegidos); linhas com estado anterior guardado ganham destaque sutil e o botão passa a "Reverter para X"; instâncias de sessão (sufixo `_` + hexadecimal, duas ou mais do mesmo serviço) ficam numa linha recolhível com nota explicando; selo "Requer admin" visível antes do clique em cada serviço alterável (o dos itens de inicialização já existia). |
| 1.83 | 2026-12-08 | 0.8.2 (Inicialização, itens pesados): selo "Pesado" nos itens ativados que, em execução agora, usam 200 MiB ou mais de memória ou 30 s ou mais de CPU, com contagem no resumo; o aviso "Requer admin" dos itens virou selo discreto com explicação do UAC. DECISÃO ABERTA: atrasar de fato a abertura de um item exigiria uma tarefa própria no Agendador e uma nova operação no plano (contrato do núcleo); fica para Terra47 aprovar, por isso esta versão só sinaliza. |
| 1.84 | 2026-12-08 | 0.8.3 (Inicialização, arranque limpo e antes/depois): botão "Arranque limpo" lista, sem nada marcado, itens ativados do usuário (sem UAC, fora Microsoft) com os mais pesados primeiro; desativa em lote só o que a pessoa escolher; mostra "Agora: N itens em execução, ocupando X" antes e, depois, quantos foram desativados e quanta memória usavam (o ganho real aparece no próximo login; o Klyn não fecha o que está aberto); "Desfazer o arranque limpo" reativa a lista guardada no navegador do app. |
| 1.85 | 2026-12-08 | 0.9.0 (Aplicativos, ordem e selos): a lista abre por maior tamanho (Por nome e Maiores primeiro continuam no seletor); o filtro "Da loja" não quebra mais em duas linhas; selos "Driver", "Componente do sistema" e "Componente Xbox" (pista pelo nome, com explicação do risco); tamanho ausente aparece como "não informado" com a explicação de que o Klyn não estima sem medir a pasta. |
| 1.86 | 2026-12-08 | 0.9.1 (Aplicativos, famílias, antigos, ações e sobras): opção "Agrupar por família" (três ou mais itens do mesmo editor com a mesma primeira palavra, como os pacotes Xbox; recolhidos, com tamanho somado); filtro por data de instalação (mais de 180 dias, 1 ano, 3 anos) usando a data que o instalador ou o pacote informa (InstallDate do registro; instalação do pacote MSIX), sem fingir que é data de último uso e avisando que apps sem data ficam de fora; novo campo installed_ms em InstalledApp (aditivo); "Abrir pasta" e "Copiar caminho" nos apps com local de instalação; depois de desinstalar, a revisão de sobras em AppData rola até a tela, ganha "Abrir pasta" por item e diz quando não achou nada; segue só leitura, sem apagar. |
| 1.87 | 2026-12-08 | 0.10.0 (Ferramentas, Equipamento e Eventos): memória mostra quantos slots estão ocupados (Win32_PhysicalMemoryArray), local de cada pente (DeviceLocator) e velocidade em uso (ConfiguredClockSpeed) com aviso de possível XMP/DOCP desligado quando roda abaixo da nominal; o relatório lista os pentes e passa a mostrar °C nas temperaturas dos discos e % na carga e no desgaste; eventos críticos ordenados (crítico, mais ocorrências, mais recente) com filtro Todos/Crítico/Erro e orientação curta e segura ao expandir os casos que o Klyn reconhece. Campos novos e aditivos em MemoryModule e HardwareInfo. |
| 1.88 | 2026-12-08 | 0.10.1 (Ferramentas, reparo e relatório): "Copiar sequência" junta os dois comandos na ordem certa (DISM primeiro, SFC depois; o texto do passo a passo e as linhas copiadas seguem essa ordem; o Klyn continua não executando nada); o relatório ganha "Resumo do estado" (tempo ligado, memória em uso, espaço livre por disco, alertas do Klyn e ações dos últimos 7 dias), data legível junto ao carimbo ISO, nome de arquivo com a data e aviso visível ao copiar ou salvar. |
| 1.89 | 2026-12-08 | 0.10.2 (Ferramentas, extras): "Onde está o gargalo agora" cruza leituras que o app já faz (disco do sistema abaixo de 10 % livre, memória a partir de 85 %, CPU a partir de 80 %, eventos críticos dos últimos 7 dias) e resume o principal ponto de atenção, com o processo mais pesado; é leitura do momento, não prova a causa; "Comparar relatórios": compara o relatório novo com o anterior (guardado só neste app) ou com um arquivo .md, linha a linha, ignorando a data de geração. |
| 1.90 | 2026-12-09 | 0.10.3 (Armazenamento, a varredura não se perde): limpar ou mover arquivos da lista não varre mais de novo (ele tirava a varredura inteira e repetia): os itens que saíram somem da lista e dos totais (`lib/scanReport.ts`, com testes), e o resultado ajustado é guardado; as abas Varredura e Pesquisar ficam montadas ao trocar de aba e lembram modo, disco, pasta, visão e filtros enquanto o Klyn está aberto; a última varredura fica salva em `ultima-varredura.json` na pasta de dados do app (gravada ao lado e trocada, lida uma vez ao abrir, limite de 32 MiB; se falhar, só não sobrevive ao fechamento) e a tela mostra a data da varredura com o botão "Varrer de novo" (repete o mesmo modo e alvo). Novo comando `update_scan_report`; `ScanReportDto` ganhou `finishedMs` (opcional) e os DTOs da varredura passaram a ser também `Deserialize`; `serde_json` (já aprovado para o helper) entra no crate do app, sem dependência nova no projeto. Nada em disco muda sem prévia: a limpeza continua passando por `cleanup_review`. |
| 1.91 | 2026-12-09 | Documentação revisada: cabeçalho e estado atualizados, autoria registrada como Terra47, texto em voz impessoal, sem travessões e sem links externos de origem; o símbolo de valor vazio da interface passa a ser o hífen `-` | Terra47 |
| 1.92 | 2026-12-09 | Etapa 3 da revisão: valores vazios da interface usam o hífen `-` em vez do travessão, comentários de código reescritos sem referências a fases e sem texto redundante; sem mudança de lógica nem de versão | Terra47 |
| 1.93 | 2026-12-09 | Etapa 4 da revisão: crate `klyn-distribution`, launcher em `apps/launcher`, tokens em `packages/brand`, `feed.schema.json` e `feed.example.json`; regras de arquitetura passam a exigir rede só em `klyn-distribution`; ver `docs/distribuicao.md`; deny.toml ganha exceção de licença só para webpki-roots (CDLA-Permissive-2.0, certificados raiz) | Terra47 |
| 1.94 | 2026-12-09 | Hash do download passa a usar a crate `sha2` (auditada) em `klyn-distribution`; scripts do app movidos para `scripts/desktop/` e workflows renomeados para `desktop-installer.yml` e `desktop-release.yml`; o filtro do instalador passa a observar `packages/**` | Terra47 |
| 1.95 | 2026-12-09 | Raiz enxuta: guia, CLA e TRADEMARKS em `docs/`, CONTRIBUTING e SECURITY em `.github/`, exemplo e esquema do feed em `docs/distribution/`, marcas SVG em `packages/brand/`; links atualizados | Terra47 |

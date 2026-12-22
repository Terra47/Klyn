/** Textos que mudam no Linux. Sobrepõem os de `pt-BR.ts` só quando o sistema é Linux. */
export const linuxPtBR = {
  gpuProcesses: {
    footnote:
      "Vem da informação gráfica do kernel de cada processo (fdinfo do DRM), a mesma fonte do nvtop. GPU é o motor mais ocupado do processo. Drivers que não a publicam, como o proprietário da NVIDIA, não aparecem. Um hífen (-) quer dizer não informado; não quer dizer zero.",
  },

  performance: {
    protectedWhy:
      "Processo essencial do sistema. Encerrá-lo poderia travar o computador, então o Klyn não oferece essa opção.",
    reasons: {
      CriticalProcess: "processo crítico do sistema",
      ShellProcess: "faz parte do ambiente gráfico",
    },
    failures: { AccessDenied: "O sistema negou o acesso; pode exigir administrador." },
    denied: "O sistema negou o acesso a este dado",
    criterion:
      'Destaque: processo com memória residente (RSS) a partir de {{limit}}. O critério é só este; ele não significa que o processo esteja com problema. Memória e CPU por processo vêm do /proc (CPU: tempo de processador usado desde a leitura anterior, dividido pelo tempo decorrido e pelos núcleos; 100 % = todos os núcleos). "Aplicativos" esconde processos do sistema e do ambiente gráfico. "Agrupar por app" junta os processos de mesmo executável e soma memória, CPU e threads.',
  },
  services: {
    sessionGroup:
      "{{count}} instâncias do mesmo modelo de serviço (não são serviços separados para você gerenciar)",
    intro:
      "Serviços do systemd e o tipo de início de cada um. O Klyn guarda o estado anterior para você poder voltar.",
    confirmBody:
      "O sistema vai pedir autorização de administrador (polkit). O estado atual fica guardado.",
    confirmStrong:
      "O Klyn não conhece este serviço ({{reason}}). Desativar algo que o sistema ou um programa usa pode causar falhas. O sistema vai pedir autorização de administrador.",
    uac: "Alterar serviços exige autorização de administrador: o sistema mostra o pedido (polkit) a cada alteração. Serviços essenciais ficam bloqueados.",
    reason: { ProtectedService: "Serviço essencial do sistema: o Klyn não altera." },
  },
  gameReport: {
    enableHelp:
      'Desligado por padrão. Uma sessão começa quando um app da lista "Apps em foco" está aberto ou, no X11, quando uma janela ocupa a tela toda. No Wayland não há forma padrão de detectar tela cheia, então só vale a lista "Apps em foco". Só vira relatório se durar 2 minutos ou mais. Os relatórios ficam só neste computador.',
  },
  tools: {
    intro:
      "Ferramentas de diagnóstico. Cada uma só roda quando você pede e mostra o que o sistema informa.",
  },
  hardware: {
    intro:
      "Descrição do computador como o kernel e o firmware informam (/proc, /sys e DMI). Somente leitura.",
    loading: "Consultando o sistema…",
    note: "Os dados vêm do que o kernel e o fabricante registram; campos que o sistema não informa aparecem como hífen (-).",
  },
  events: {
    intro:
      "Lê o journal do systemd e agrupa os erros e eventos críticos dos últimos 7 dias. Só leitura; não apaga nem altera o journal. Sem estar nos grupos adm ou systemd-journal, o sistema entrega apenas as mensagens do seu usuário.",
    footnote:
      "Mostra no máximo 200 eventos por nível. Muitos erros do journal são comuns e inofensivos; a dica aparece só para casos que o Klyn reconhece com certeza.",
    hint: {
      BlueScreen: "O kernel registrou uma falha grave do sistema.",
      ServiceFailed: "Um serviço do systemd falhou ao iniciar ou parou de repente.",
    },
  },
  battery: {
    intro:
      "Mostra a carga e o desgaste da bateria como o kernel informa. Só consulta; não altera nada.",
  },
  report: { saved: "Arquivo {{name}} gerado. Ele fica na pasta de downloads." },
  bottleneck: {
    disk: "O disco do sistema ({{mount}}) tem só {{free}} % livre; abaixo de 10 % o sistema e os programas ficam lentos.",
  },
  autoClean: {
    intro:
      "Programa o sistema para limpar algumas pastas de tempos em tempos, com o Klyn fechado. Vem desligada. Só mexe nas pastas que você marcar abaixo e em itens parados há tempo.",
    unsupported: "A limpeza automática não está disponível neste sistema.",
    rules:
      "Os itens vão para a quarentena do Klyn (ou para a Lixeira, se foi o que você escolheu nas Configurações) e nunca são apagados de vez. Se o computador estiver desligado no horário, a limpeza roda quando ele ligar. A tarefa é um timer do systemd só do seu usuário, sem permissão de administrador.",
    taskMissing:
      "A limpeza está ligada, mas o timer do systemd não foi encontrado (alguém pode tê-lo apagado). Clique em Salvar para recriá-lo.",
  },
  search: {
    intro:
      "Procura por nome, tipo, tamanho e idade. Pesquisar só lê. Para apagar, você marca os arquivos, vê a lista e confirma; o destino (quarentena, Lixeira ou apagar de vez) é o das Configurações.",
    blocked: { personal: "pasta pessoal: apague pelo gerenciador de arquivos" },
  },
  diskHealth: {
    intro:
      "Mostra o que o sistema consegue ler de cada disco. Só consulta; não altera nada no disco. A tabela SMART exige acesso privilegiado: o Klyn só a lê quando você pedir, com a sua senha.",
    readSmart: "Ler SMART com permissão de administrador",
    readingSmart: "Lendo...",
    readSmartHint:
      "O sistema vai pedir a sua senha uma vez. A leitura só consulta os discos e não altera nada.",
    readSmartError: "Não foi possível ler o SMART: {{reason}}",
    summaryState: "O sistema informa: {{state}}",
    none: "O sistema não listou nenhum disco físico.",
    smartNote: {
      needsAdmin:
        "A tabela SMART exige acesso privilegiado ao disco. Use o botão acima para ler com a sua autorização.",
      noTool:
        "A tabela SMART é lida pelo programa smartctl, que não está instalado (pacote smartmontools).",
      notAta: "Discos NVMe e USB não têm a tabela SMART clássica.",
      unreadable: "O sistema não entregou a tabela SMART deste disco.",
    },
  },
  apps: {
    leftoversNone:
      "Não achei pastas ligadas a este programa na sua pasta pessoal. Isso não garante que não sobrou nada em outros lugares.",
    intro: "Programas instalados no computador (pacotes do sistema, Flatpak e Snap).",
    confirmBody:
      "O Klyn vai pedir ao gerenciador de pacotes que remova o programa. O sistema pode pedir autorização de administrador (polkit).",
    reasons: { ProtectedApp: "componente de que o sistema, drivers ou o próprio Klyn dependem" },
    failures: { AccessDenied: "o sistema negou o acesso" },
  },
  cleanBoot: {
    intro:
      "Itens do seu usuário que abrem junto com a sessão. Nada vem marcado: escolha o que não precisa abrir no login. Dá para desfazer pelo botão abaixo ou pelo interruptor de cada item.",
    undone: "{{count}} itens voltaram a iniciar com a sessão.",
  },
  startup: {
    intro: "O que inicia junto com a sessão e onde cada item está registrado.",
    impactNote:
      "Medido agora nos processos em execução deste programa: memória em uso e CPU acumulada desde que iniciaram. Não é uma previsão do custo na inicialização.",
    help: "O Klyn ativa e desativa itens de autostart (XDG) do seu usuário e de todos os usuários (os de todos os usuários pedem administrador), além de unidades do systemd do usuário. Nada é apagado e dá para reverter aqui.",
    cannotToggle: "Item do sistema: o Klyn não altera.",
    needsAdminNote: "Alterar este item abre o pedido de autorização do sistema (polkit).",
    heavyNote:
      "Em uso agora: 200 MiB ou mais de memória, ou 30 s ou mais de CPU. Pode atrasar o início da sessão; desativar aqui só impede que abra no próximo login.",
    nowEnabled: "{{name}} vai iniciar com a sessão.",
    nowDisabled: "{{name}} não vai mais iniciar com a sessão.",
  },
  memory: {
    ringWhy: "O sistema não informou o total e o disponível, então o Klyn não desenha o anel.",
    standbyWhy:
      "Cache de arquivos e buffers, mantidos para acelerar. O kernel devolve na hora se precisar.",
    compressedWhy: "Memória que o kernel comprime (zram ou zswap) para evitar usar o disco.",
    kernelWhy: "Memória do próprio kernel e dos drivers.",
    explainUsed:
      'Memória "em uso" alta é normal no Linux: o kernel usa a RAM livre como cache de arquivos para o computador ficar mais rápido e devolve na hora que um programa pede. O que importa é o commit e a troca (swap).',
    explainNoClean:
      'O Klyn não "limpa a RAM": isso não acelera nada e só força o kernel a recarregar dados do disco. Se faltar memória de verdade, a saída segura é fechar programas pesados (veja Desempenho) ou adicionar RAM.',
    processesWhy:
      "Os 15 que mais usam memória privada (a que só o processo usa). Memória em uso por um programa aberto é normal; o que importa é se está crescendo sem parar. Encerrar um programa libera a memória dele, mas trabalho não salvo nele se perde. Processos essenciais do sistema aparecem como protegidos.",
    growthRule:
      "Indício de vazamento: a memória privada subiu pelo menos 50 MiB em 10 min ou mais, de forma estável (R² ≥ 0,9). É um indício, não prova: um programa pode estar só carregando dados. O Klyn não fecha nada sozinho; se decidir fechar, use a tela Desempenho, que mostra o que será afetado. Processos críticos do sistema são protegidos e nunca podem ser encerrados.",
  },
  storage: {
    cleanup: {
      planTitle: { recycle: "O que será enviado para a Lixeira" },
      allowed: {
        recycle:
          "Permitido. Vai para a Lixeira do seu usuário; restaure pelo gerenciador de arquivos.",
        permanent:
          "Permitido. Será apagado de vez, sem volta (pode pedir autorização de administrador).",
      },
      confirm: { recycle: "Enviar para a Lixeira" },
      result: {
        recycle: "{{ok}} item(ns) enviado(s) para a Lixeira; {{bad}} não puderam ser enviados.",
      },
      needsPermanent:
        "Esta categoria precisa de administrador e apaga de vez. Habilite a exclusão permanente nas Configurações para usá-la.",
      elevation: "Precisa de autorização de administrador para limpar.",
    },
  },
  focus: {
    settings: {
      intro:
        "Em vez de fechar programas, o Modo Foco liga o perfil de energia de desempenho (quando o sistema tem o power-profiles-daemon) e, no X11, reconhece programas em tela cheia. Ao desligar, tudo volta ao que era.",
      never:
        "O Modo Foco não fecha programas, não usa driver e não muda a prioridade de processos que você não poderia restaurar sozinho. Só faz o que pode ser desfeito.",
    },
  },
  dashboard: {
    detailsHelp: "De onde vem cada número e o que o sistema respondeu.",
    temperatureWhy:
      "O kernel só expõe a temperatura quando o hardware tem sensor e driver carregado. O Klyn não estima nem inventa esse valor.",
  },
  modules: { startup: { description: "Itens e serviços que iniciam com a sessão." } },
  temperature: {
    fallback: "usando a zona térmica do sistema porque não há resposta de: {{list}}",
    approximate: "aproximada: zona térmica do sistema, não é o chip em si",
    why: {
      cpu: "O kernel não expôs sensor de temperatura do processador. Carregar o módulo certo (por exemplo coretemp, k10temp ou zenpower) costuma resolver. O Klyn não instala driver nenhum para isso.",
      gpu: "Nenhum sensor de temperatura da placa de vídeo foi encontrado. Em NVIDIA, o driver proprietário é necessário; em AMD e Intel, o driver do kernel (amdgpu, i915) expõe o sensor.",
    },
    sources: { acpi: "zona térmica do sistema" },
  },
  relief: {
    intro:
      "O Klyn procura programas em segundo plano de uma lista fechada e revisada, que não têm janela agora. Você vê a lista antes, marca o que quiser e confirma. Nada é encerrado sozinho.",
    resultFailed_one: "{{count}} não foi encerrado (já tinha mudado ou o sistema negou).",
    resultFailed_other: "{{count}} não foram encerrados (já tinham mudado ou o sistema negou).",
    freedNone:
      "A memória disponível não aumentou de forma medível: o sistema já reaproveitou o espaço.",
    mayReopen: "O sistema ou o próprio programa pode reabrir alguns deles, e isso é normal.",
    cacheNote:
      "O Klyn não mexe na memória em cache do kernel: ela guarda arquivos usados recentemente e deixa o computador mais rápido.",
  },
  background: {
    body: "Fechar pelo X esconde a janela, mas o Klyn segue aberto na bandeja do sistema. Em alguns ambientes (como o GNOME sem extensão de indicadores) a bandeja não aparece.",
  },
  settings: {
    backgroundHelp:
      "Ligado, o X só esconde a janela e o Klyn continua na bandeja do sistema. Para sair de verdade, use “Sair” no menu do ícone. Desligado, o X fecha o programa. Em ambientes sem bandeja (como o GNOME puro), deixe desligado.",
    quarantineHelp:
      "Quando o Klyn remove algo que não vai para a Lixeira, o item fica guardado e pode ser restaurado até este prazo. Depois disso é apagado de vez.",
    destinationHelp:
      "Quarentena guarda os itens e permite restaurar pelo Klyn. Lixeira envia para a Lixeira do seu usuário. Exclusão permanente apaga de vez, sem volta, e libera a limpeza de caches do sistema, como /var/cache/apt (pede autorização de administrador).",
    destinations: { recycle: "Lixeira do sistema" },
  },
};

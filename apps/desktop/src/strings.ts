// Textos da interface em pt-BR. A biblioteca de i18n e o idioma inglês entram na Fase 2.
export const t = {
  appName: "Klyn",
  cpuTitle: "Uso de CPU",
  waiting: "Aguardando a primeira amostra…",
  unavailable: "Indisponível neste computador",
  windowLabel: (ms: number) => `média de ${(ms / 1000).toFixed(1).replace(".", ",")} s`,
  sourceLabel: "Fonte",
  errorTitle: "Não foi possível ler a CPU",
} as const;

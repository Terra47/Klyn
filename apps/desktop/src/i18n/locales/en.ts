import type { ptBR } from "./pt-BR";

type Messages = typeof ptBR;

export const en: Messages = {
  appName: "Klyn",
  cpu: {
    title: "CPU usage",
    waiting: "Waiting for the first sample…",
    unavailable: "Not available on this computer",
    window: "average of {{seconds}} s",
    source: "Source",
    error: "Could not read the CPU",
  },
  settings: {
    language: "Language",
    theme: "Theme",
    themeSystem: "System",
    themeDark: "Dark",
    themeLight: "Light",
  },
};

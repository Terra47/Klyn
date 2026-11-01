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
  nav: { label: "Modules", skip: "Skip to content" },
  modules: {
    notReady:
      "This module is not available yet. It arrives in Phase {{phase}} of the plan, with real data.",
    dashboard: { name: "Dashboard", description: "Overview of this computer." },
    performance: { name: "Performance", description: "Real-time usage and top consumers." },
    memory: { name: "Memory", description: "Memory use, commit and per-process consumption." },
    storage: { name: "Storage", description: "Disk usage and temporary files." },
    startup: { name: "Startup", description: "Items and services that start with Windows." },
    apps: { name: "Apps", description: "Installed programs." },
    tools: { name: "Tools", description: "System diagnostics and reports." },
    cloud: { name: "Cloud", description: "Account, devices and sync." },
  },
  settings: {
    title: "Settings",
    language: "Language",
    theme: "Theme",
    languages: { "pt-BR": "Português (Brasil)", en: "English" },
    themes: { system: "System", dark: "Dark", light: "Light" },
  },
};

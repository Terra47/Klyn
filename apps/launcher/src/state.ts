/** Estado do launcher, devolvido por `check_update` no lado Rust. */
export interface UpdateStatus {
  installed: string | null;
  latest: string;
  updateAvailable: boolean;
  launcherSupported: boolean;
  platform: string;
  platformNotice: string | null;
  news: { id: string; title: string; date: string; body: string }[];
}

export type Action =
  | "install"
  | "update"
  | "launch"
  | "launcher-outdated"
  | "no-build";

/** Escolhe a ação principal a mostrar. O launcher desatualizado vence qualquer outra. */
export function primaryAction(s: UpdateStatus): Action {
  if (!s.launcherSupported) return "launcher-outdated";
  if (s.installed === null) return s.platformNotice ? "no-build" : "install";
  return s.updateAvailable ? "update" : "launch";
}

export const LABELS: Record<Action, string> = {
  install: "Instalar",
  update: "Atualizar",
  launch: "Abrir o Klyn",
  "launcher-outdated": "Atualize o launcher",
  "no-build": "Sem build para este sistema",
};

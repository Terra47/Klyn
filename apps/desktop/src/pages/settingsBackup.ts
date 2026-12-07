import { THEMES, type Theme } from "../lib/theme";
import { LANGUAGES, type Language } from "../i18n";

export const BACKUP_VERSION = 1;
const RETENTIONS = ["7d", "30d", "3m"] as const;
const DESTINATIONS = ["quarantine", "recycle"] as const;

export type SettingsBackup = {
  app: "klyn";
  version: number;
  theme: Theme;
  language: Language;
  quarantineRetention: (typeof RETENTIONS)[number];
  cleanupDestination: (typeof DESTINATIONS)[number];
};

const isOneOf = <T extends string>(list: readonly T[], v: unknown): v is T =>
  typeof v === "string" && (list as readonly string[]).includes(v);

/**
 * Monta o arquivo de backup só com preferências. Exclusão permanente nunca entra no
 * backup: se estiver ativa, o backup guarda "quarentena" (restaurar nunca liga isso sozinho).
 */
export function buildBackup(input: {
  theme: Theme;
  language: Language;
  quarantineRetention: string;
  cleanupDestination: string;
}): SettingsBackup {
  return {
    app: "klyn",
    version: BACKUP_VERSION,
    theme: input.theme,
    language: input.language,
    quarantineRetention: isOneOf(RETENTIONS, input.quarantineRetention)
      ? input.quarantineRetention
      : "7d",
    cleanupDestination: isOneOf(DESTINATIONS, input.cleanupDestination)
      ? input.cleanupDestination
      : "quarantine",
  };
}

/** Lê e valida um backup. Qualquer campo fora do esperado invalida o arquivo inteiro. */
export function parseBackup(text: string): SettingsBackup | null {
  if (text.length > 4096) return null;
  let v: unknown;
  try {
    v = JSON.parse(text);
  } catch {
    return null;
  }
  if (typeof v !== "object" || v === null) return null;
  const o = v as Record<string, unknown>;
  if (o.app !== "klyn" || o.version !== BACKUP_VERSION) return null;
  if (
    !isOneOf(THEMES, o.theme) ||
    !isOneOf(LANGUAGES, o.language) ||
    !isOneOf(RETENTIONS, o.quarantineRetention) ||
    !isOneOf(DESTINATIONS, o.cleanupDestination)
  ) {
    return null;
  }
  return {
    app: "klyn",
    version: BACKUP_VERSION,
    theme: o.theme,
    language: o.language,
    quarantineRetention: o.quarantineRetention,
    cleanupDestination: o.cleanupDestination,
  };
}

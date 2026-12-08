const SKIP = new Set(["microsoft", "windows", "the", "visual", "update", "app", "apps"]);

/** Palavra que abre o nome, sem pontuação; `null` se for genérica demais para formar família. */
function firstWord(name: string): string | null {
  const w = name
    .trim()
    .split(/[\s\-_.(]+/)[0]
    ?.toLowerCase()
    .replace(/[^\p{L}\p{N}]/gu, "");
  return w && w.length >= 3 && !SKIP.has(w) ? w : null;
}

export type AppRow<T> = { kind: "app"; app: T } | { kind: "family"; key: string; apps: T[] };

/**
 * Junta aplicativos do mesmo editor que começam com a mesma palavra (ex.: os pacotes "Xbox ..."),
 * desde que sejam `min` ou mais. A ordem de entrada é mantida pela primeira ocorrência.
 */
export function groupFamilies<T extends { name: string; publisher?: string | null }>(
  list: T[],
  min = 3,
): AppRow<T>[] {
  const keyOf = (a: T) => {
    const w = firstWord(a.name);
    return w ? `${a.publisher ?? ""}|${w}` : null;
  };
  const counts = new Map<string, T[]>();
  for (const a of list) {
    const k = keyOf(a);
    if (k) counts.set(k, [...(counts.get(k) ?? []), a]);
  }
  const rows: AppRow<T>[] = [];
  const done = new Set<string>();
  for (const a of list) {
    const k = keyOf(a);
    const members = k ? counts.get(k) : undefined;
    if (k && members && members.length >= min) {
      if (!done.has(k)) {
        done.add(k);
        rows.push({ kind: "family", key: k, apps: members });
      }
    } else {
      rows.push({ kind: "app", app: a });
    }
  }
  return rows;
}

/** Nome mostrado no grupo: a palavra com a capitalização do primeiro membro. */
export function familyTitle(apps: { name: string }[]): string {
  const first = apps[0]?.name.trim().split(/[\s\-_.(]+/)[0] ?? "";
  return first;
}

const DAY = 86_400_000;
export const AGES = { any: 0, "180": 180 * DAY, "365": 365 * DAY, "1095": 1095 * DAY } as const;
export type AgeKey = keyof typeof AGES;

/** Instalado há mais do que o limite. Sem data informada, não entra (a tela avisa disso). */
export function olderThan(installedMs: number | null | undefined, age: AgeKey, now: number) {
  if (age === "any") return true;
  return installedMs != null && now - installedMs >= AGES[age];
}

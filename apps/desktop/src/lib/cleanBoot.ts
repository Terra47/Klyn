import type { StartupItemDto } from "../bindings";

type Candidate = Pick<
  StartupItemDto,
  "enabled" | "canToggle" | "needsAdmin" | "source" | "publisher" | "name" | "impact"
>;

/**
 * Itens que o "Arranque limpo" pode sugerir: ativados, do próprio usuário (sem pedir
 * administrador), que não são da Microsoft. Nada vem marcado; quem escolhe é a pessoa.
 */
export function cleanBootCandidates<T extends Candidate>(items: T[]): T[] {
  return items
    .filter(
      (i) =>
        i.enabled &&
        i.canToggle &&
        !i.needsAdmin &&
        (i.source === "run_user" || i.source === "folder_user") &&
        !/microsoft/i.test(i.publisher ?? ""),
    )
    .sort(
      (a, b) =>
        (b.impact?.workingSetBytes ?? -1) - (a.impact?.workingSetBytes ?? -1) ||
        a.name.localeCompare(b.name),
    );
}

export type Snapshot = { running: number; bytes: number };

/** Quantos itens estão em execução agora e quanta memória ocupam. */
export function snapshot(items: Pick<StartupItemDto, "impact">[]): Snapshot {
  const running = items.filter((i) => i.impact);
  return {
    running: running.length,
    bytes: running.reduce((n, i) => n + (i.impact?.workingSetBytes ?? 0), 0),
  };
}

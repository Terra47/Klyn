import type { EventGroupDto } from "../bindings";

export type EventFilter = "all" | "critical" | "error";

/** Críticos primeiro; dentro de cada nível, mais ocorrências e depois a data mais recente. */
export function sortEvents(list: EventGroupDto[]): EventGroupDto[] {
  return [...list].sort(
    (a, b) =>
      Number(b.critical) - Number(a.critical) ||
      b.count - a.count ||
      Date.parse(b.lastTime) - Date.parse(a.lastTime) ||
      0,
  );
}

export function filterEvents(list: EventGroupDto[], f: EventFilter): EventGroupDto[] {
  if (f === "all") return list;
  return list.filter((e) => e.critical === (f === "critical"));
}

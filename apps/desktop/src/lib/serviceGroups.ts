/** Serviços por sessão do Windows terminam em `_` e 4 a 8 dígitos hexadecimais (ex.: `AarSvc_12b92a`). */
const SESSION_SUFFIX = /^(.+)_[0-9a-f]{4,8}$/i;

export function sessionBase(name: string): string | null {
  const m = SESSION_SUFFIX.exec(name);
  return m?.[1] ?? null;
}

export type Row<T> =
  { kind: "service"; service: T } | { kind: "group"; base: string; members: T[] };

/**
 * Junta as instâncias da sessão do mesmo serviço (duas ou mais) numa linha só. Serviços comuns
 * e instâncias isoladas continuam como estão. A ordem de entrada é mantida pela primeira
 * ocorrência de cada grupo.
 */
export function groupSessionServices<T extends { name: string }>(list: T[]): Row<T>[] {
  const byBase = new Map<string, T[]>();
  for (const s of list) {
    const b = sessionBase(s.name);
    if (b) byBase.set(b, [...(byBase.get(b) ?? []), s]);
  }
  const rows: Row<T>[] = [];
  const done = new Set<string>();
  for (const s of list) {
    const b = sessionBase(s.name);
    const members = b ? byBase.get(b) : undefined;
    if (b && members && members.length >= 2) {
      if (!done.has(b)) {
        done.add(b);
        rows.push({ kind: "group", base: b, members });
      }
    } else {
      rows.push({ kind: "service", service: s });
    }
  }
  return rows;
}

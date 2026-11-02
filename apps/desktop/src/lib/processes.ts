import type { ProcessDto_Deserialize as Process } from "../bindings";

/** Memória residente a partir da qual um processo é destacado (1 GiB). Critério mostrado na tela. */
export const HIGH_MEMORY_BYTES = 1024 ** 3;

export function isHighMemory(p: Process): boolean {
  return p.workingSetBytes != null && p.workingSetBytes >= HIGH_MEMORY_BYTES;
}

/** Filtra por nome, caminho ou PID, sem diferenciar maiúsculas. Consulta vazia não filtra. */
export function filterProcesses(rows: readonly Process[], query: string): Process[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...rows];
  return rows.filter(
    (p) =>
      p.name.toLowerCase().includes(q) ||
      (p.path ?? "").toLowerCase().includes(q) ||
      String(p.pid) === q,
  );
}

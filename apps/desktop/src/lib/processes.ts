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

export type ProcessFilter = "apps" | "all" | "high" | "focus";

/** Pasta do Windows (System32 etc.): serviços e componentes internos, não aplicativos. */
const WINDOWS_DIR = /^[a-z]:\\windows\\/i;

/** Serviço ou componente interno: protegido, sem caminho legível ou dentro da pasta do Windows. */
export function isSystemProcess(p: Process): boolean {
  return p.protected || !p.path || WINDOWS_DIR.test(p.path);
}

/** Nome do executável em minúsculas, como as listas do Modo Foco guardam. */
export function exeKey(name: string): string {
  return name.trim().toLowerCase();
}

/** Aplica o filtro rápido escolhido. `focusNames` são os nomes das duas listas do Modo Foco. */
export function applyProcessFilter(
  rows: readonly Process[],
  filter: ProcessFilter,
  focusNames: ReadonlySet<string>,
): Process[] {
  switch (filter) {
    case "apps":
      return rows.filter((p) => !isSystemProcess(p));
    case "high":
      return rows.filter(isHighMemory);
    case "focus":
      return rows.filter((p) => focusNames.has(exeKey(p.name)));
    default:
      return [...rows];
  }
}

export type SortKey = "name" | "cpu" | "memory" | "threads" | "pid";
export type SortDir = "asc" | "desc";

export type ProcessGroup = {
  /** Chave do grupo: nome do executável em minúsculas. */
  key: string;
  /** Nome mostrado (o do primeiro processo, com a grafia original). */
  name: string;
  members: Process[];
  /** Soma da memória, sem contar processos que o Windows negou. `null` se nenhum respondeu. */
  workingSetBytes: number | null;
  cpuPercent: number | null;
  threads: number | null;
};

function sum(values: (number | null | undefined)[]): number | null {
  const known = values.filter((v): v is number => v != null);
  return known.length ? known.reduce((a, b) => a + b, 0) : null;
}

/** Junta os processos de mesmo executável (navegador, Electron, etc.). */
export function groupProcesses(rows: readonly Process[]): ProcessGroup[] {
  const map = new Map<string, Process[]>();
  for (const p of rows) {
    const k = exeKey(p.name);
    const list = map.get(k);
    if (list) list.push(p);
    else map.set(k, [p]);
  }
  return [...map.entries()].map(([key, members]) => ({
    key,
    name: members[0]?.name ?? key,
    members,
    workingSetBytes: sum(members.map((m) => m.workingSetBytes)),
    cpuPercent: sum(members.map((m) => m.cpuPercent)),
    threads: sum(members.map((m) => m.threads)),
  }));
}

type Sortable = {
  name: string;
  pid?: number;
  workingSetBytes?: number | null;
  cpuPercent?: number | null;
  threads?: number | null;
};

/** Ordena por coluna; valores ausentes ficam sempre no fim, nos dois sentidos. */
export function sortBy<T extends Sortable>(rows: readonly T[], key: SortKey, dir: SortDir): T[] {
  const factor = dir === "asc" ? 1 : -1;
  const num = (r: T): number | null =>
    key === "memory"
      ? (r.workingSetBytes ?? null)
      : key === "cpu"
        ? (r.cpuPercent ?? null)
        : key === "threads"
          ? (r.threads ?? null)
          : (r.pid ?? null);
  return [...rows].sort((a, b) => {
    if (key === "name") return a.name.toLowerCase().localeCompare(b.name.toLowerCase()) * factor;
    const [x, y] = [num(a), num(b)];
    if (x == null && y == null) return 0;
    if (x == null) return 1;
    if (y == null) return -1;
    return (x - y) * factor;
  });
}

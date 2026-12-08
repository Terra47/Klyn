import type { ActivityDto } from "../bindings";

export type ActivityGroup = {
  key: string;
  operation: string;
  status: string;
  atMs: number | null;
  items: ActivityDto[];
};

/** Ações seguidas da mesma operação e do mesmo resultado, feitas em até 2 minutos, viram um item. */
const WINDOW_MS = 120_000;

export function groupActivity(list: ActivityDto[]): ActivityGroup[] {
  const out: ActivityGroup[] = [];
  list.forEach((a, i) => {
    const last = out[out.length - 1];
    const close =
      last !== undefined &&
      last.operation === a.operation &&
      last.status === a.status &&
      last.atMs != null &&
      a.recordedAtMs != null &&
      Math.abs(last.atMs - a.recordedAtMs) <= WINDOW_MS;
    if (close) last.items.push(a);
    else
      out.push({
        key: `${a.recordedAtMs}:${i}`,
        operation: a.operation,
        status: a.status,
        atMs: a.recordedAtMs ?? null,
        items: [a],
      });
  });
  return out;
}

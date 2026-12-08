import type { EventGroupDto, ProcessDto, Snapshot } from "../bindings";

export type Attention = {
  key: "disk" | "memory" | "cpu" | "events";
  params: Record<string, unknown>;
};

export const DISK_FREE_LOW_PERCENT = 10;
export const MEMORY_HIGH_PERCENT = 85;
export const CPU_HIGH_PERCENT = 80;

/**
 * Pontos de atenção agora, do mais importante ao menos: disco do sistema quase cheio, memória
 * alta, CPU alta e eventos críticos dos últimos 7 dias. Só cruza leituras que o app já fez; lista
 * vazia significa que nenhuma regra foi atingida (não que o computador esteja perfeito).
 */
export function attentionPoints(
  snapshot: Snapshot | null,
  processes: ProcessDto[] | null,
  events: EventGroupDto[] | null,
): Attention[] {
  const out: Attention[] = [];
  if (snapshot) {
    const sys = snapshot.volumes.find((v) => v.isSystem && v.totalBytes && v.freeBytes != null);
    if (sys && sys.totalBytes && sys.freeBytes != null) {
      const free = (sys.freeBytes / sys.totalBytes) * 100;
      if (free < DISK_FREE_LOW_PERCENT)
        out.push({ key: "disk", params: { mount: sys.mount, free: Math.round(free) } });
    }
    const mem = snapshot.memory.usedPercent.value;
    if (mem != null && mem >= MEMORY_HIGH_PERCENT) {
      const top = [...(processes ?? [])].sort(
        (a, b) => (b.workingSetBytes ?? 0) - (a.workingSetBytes ?? 0),
      )[0];
      out.push({
        key: "memory",
        params: {
          percent: Math.round(mem),
          top: top?.name ?? "",
          topBytes: top?.workingSetBytes ?? 0,
        },
      });
    }
    const cpu = snapshot.cpu.value;
    if (cpu != null && cpu >= CPU_HIGH_PERCENT) {
      const top = [...(processes ?? [])].sort(
        (a, b) => (b.cpuPercent ?? 0) - (a.cpuPercent ?? 0),
      )[0];
      out.push({ key: "cpu", params: { percent: Math.round(cpu), top: top?.name ?? "" } });
    }
  }
  const critical = (events ?? []).filter((e) => e.critical).reduce((n, e) => n + e.count, 0);
  if (critical > 0) out.push({ key: "events", params: { count: critical } });
  return out;
}

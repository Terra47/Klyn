export const HEAVY_MEMORY_BYTES = 200 * 1024 * 1024;
export const HEAVY_CPU_MS = 30_000;

type Measured = {
  enabled: boolean;
  impact?: { workingSetBytes: number | null; cpuTimeMs: number | null } | null;
};

/**
 * "Pesado": item que inicia com o Windows e, em execução agora, usa pelo menos 200 MiB de memória
 * ou acumulou 30 s de CPU. É uma medição do presente, não uma previsão do custo no arranque.
 */
export function isHeavy(i: Measured): boolean {
  if (!i.enabled || !i.impact) return false;
  return (
    (i.impact.workingSetBytes ?? 0) >= HEAVY_MEMORY_BYTES ||
    (i.impact.cpuTimeMs ?? 0) >= HEAVY_CPU_MS
  );
}

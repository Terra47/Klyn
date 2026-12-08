import type { QuadrantId } from "../brand/pieces";
import type { QuadrantValues } from "./snapshot";

/** A partir daqui o quadrante ganha destaque no Painel (antes de qualquer regra de alerta). */
export const ATTENTION_AT = 80;

/** Para onde o Klyn leva a pessoa quando um quadrante passa do limite de atenção. */
export const ATTENTION_ACTION: Record<QuadrantId, { to: string; hash?: string }> = {
  cpu: { to: "/performance" },
  gpu: { to: "/performance" },
  memory: { to: "/memory" },
  disk: { to: "/storage", hash: "limpeza" },
};

export function attentionOf(values: QuadrantValues): QuadrantId[] {
  return (["cpu", "memory", "gpu", "disk"] as const).filter((id) => {
    const v = values[id];
    return v !== null && v >= ATTENTION_AT;
  });
}

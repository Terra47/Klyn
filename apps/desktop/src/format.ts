import type { CpuSample_Deserialize as CpuSample } from "./bindings";

export type CpuView =
  | { kind: "value"; text: string; unit: string; windowMs: number; source: string }
  | { kind: "unavailable"; reason: string; source: string };

/** Converte uma amostra do núcleo no que a tela mostra. Nunca inventa um valor ausente. */
export function toCpuView(sample: CpuSample): CpuView {
  if (sample.value == null) {
    return {
      kind: "unavailable",
      reason: sample.unavailableReason ?? "motivo não informado",
      source: sample.source,
    };
  }
  return {
    kind: "value",
    text: sample.value.toFixed(1).replace(".", ","),
    unit: sample.unit,
    windowMs: sample.windowMs,
    source: sample.source,
  };
}

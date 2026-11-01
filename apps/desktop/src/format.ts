import type { CpuSample_Deserialize as CpuSample } from "./bindings";

export type CpuView =
  | { kind: "value"; text: string; unit: string; windowMs: number; source: string }
  | { kind: "unavailable"; reason: string; source: string };

/** Converte uma amostra do núcleo no que a tela mostra. Nunca inventa um valor ausente. */
export function toCpuView(sample: CpuSample, locale = "pt-BR"): CpuView {
  if (sample.value == null) {
    return {
      kind: "unavailable",
      reason: sample.unavailableReason ?? "motivo não informado",
      source: sample.source,
    };
  }
  return {
    kind: "value",
    text: formatNumber(sample.value, locale),
    unit: sample.unit,
    windowMs: sample.windowMs,
    source: sample.source,
  };
}

/** Uma casa decimal, com o separador do idioma da interface. */
export function formatNumber(value: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  }).format(value);
}

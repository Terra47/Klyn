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

/** Contagem inteira, com o separador de milhar do idioma. */
export function formatCount(value: number, locale: string): string {
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(value);
}

/** Tamanho em unidades binárias (KiB, MiB, GiB, TiB), uma casa decimal. */
export function formatBytes(bytes: number, locale: string): string {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = bytes;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i += 1;
  }
  const digits = i === 0 ? 0 : 1;
  return `${new Intl.NumberFormat(locale, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(value)} ${units[i]}`;
}

/** Divide segundos em dias, horas, minutos e segundos. */
export function splitUptime(seconds: number): {
  days: number;
  hours: number;
  minutes: number;
  seconds: number;
} {
  const total = Math.max(0, Math.floor(seconds));
  return {
    days: Math.floor(total / 86400),
    hours: Math.floor((total % 86400) / 3600),
    minutes: Math.floor((total % 3600) / 60),
    seconds: total % 60,
  };
}

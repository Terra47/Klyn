type Module = { speedMhz?: number | null; configuredMhz?: number | null };

/** O pente está rodando abaixo da velocidade nominal (pode ser XMP/DOCP desligado na BIOS). */
export function memoryBelowRated(m: Module): boolean {
  return m.speedMhz != null && m.configuredMhz != null && m.configuredMhz < m.speedMhz;
}

/** "3600 MHz" ou "rodando a 2133 MHz (nominal 3600 MHz)"; vazio se nada foi informado. */
export function memorySpeed(
  m: Module,
  t: (key: string, opts?: Record<string, unknown>) => string,
): string | null {
  if (m.speedMhz == null && m.configuredMhz == null) return null;
  if (memoryBelowRated(m))
    return t("hardware.runningBelow", { now: m.configuredMhz, rated: m.speedMhz });
  return `${m.configuredMhz ?? m.speedMhz} MHz`;
}

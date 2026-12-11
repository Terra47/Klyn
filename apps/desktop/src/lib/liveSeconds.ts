import { useEffect, useRef, useState } from "react";

/**
 * Tempo ligado com os segundos andando todo segundo: parte da última leitura e conta o relógio daqui.
 * Nunca volta atrás por causa de uma leitura nova, então os números não piscam nem pulam.
 */
export function useLiveSeconds(reading: number | null): number | null {
  const base = useRef<{ value: number; at: number } | null>(null);
  const [shown, setShown] = useState<number | null>(reading);

  useEffect(() => {
    base.current = reading === null ? null : { value: reading, at: performance.now() };
    if (reading === null) setShown(null);
    else setShown((prev) => (prev === null || Math.abs(reading - prev) > 5 ? reading : prev));
  }, [reading]);

  useEffect(() => {
    const id = window.setInterval(() => {
      if (document.visibilityState !== "visible") return;
      const b = base.current;
      if (!b) return;
      // Mostra só segundos inteiros: sem mudança de número, não há novo desenho.
      const candidate = Math.floor(b.value + (performance.now() - b.at) / 1000);
      setShown((prev) => (prev === null ? candidate : Math.max(prev, candidate)));
    }, 500);
    return () => window.clearInterval(id);
  }, []);

  return shown;
}

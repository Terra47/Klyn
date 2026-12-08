import { useEffect, useState } from "react";
import { commands, type IoRatesDto } from "../bindings";

/** Intervalo entre leituras de disco e rede. */
const IO_MS = 2000;

/** Vazão de disco e rede (PDH). `error` vem quando a leitura não existe nesta máquina. */
export function useIoRates(): { rates: IoRatesDto | null; error: string | null } {
  const [rates, setRates] = useState<IoRatesDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    let timer = 0;
    const load = async () => {
      if (!document.hidden) {
        const r = await commands.ioRates();
        if (!alive) return;
        if (r.status === "ok") {
          setRates(r.data);
          setError(null);
        } else {
          setError(r.error);
        }
      }
      timer = window.setTimeout(() => void load(), IO_MS);
    };
    void load();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, []);
  return { rates, error };
}

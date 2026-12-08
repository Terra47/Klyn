import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { commands, type TemperatureDto, type TempReadingDto } from "../bindings";

/** Intervalos entre varreduras: rápido quando as fontes são o driver da placa ou memória compartilhada;
 * o WMI leva centenas de milissegundos, então com ele não vale atualizar a cada 2 s. */
const FAST_MS = 2000;
const SLOW_MS = 5000;
const FAST_SOURCES = new Set(["nvml", "hwinfo", "msiAfterburner", "coreTemp"]);

export function refreshMs(t: TemperatureDto | null): number {
  if (!t) return FAST_MS;
  const fast = (r: TempReadingDto | null | undefined) => !r || FAST_SOURCES.has(r.source);
  return fast(t.cpu) && fast(t.gpu) && (t.cpu || t.gpu) ? FAST_MS : SLOW_MS;
}

type State = {
  temp: TemperatureDto | null;
  error: string | null;
  /** Avisa que uma tela está usando a temperatura (a leitura só roda enquanto há quem use). */
  subscribe: () => () => void;
};

const Ctx = createContext<State>({ temp: null, error: null, subscribe: () => () => undefined });

/**
 * Uma única leitura de temperatura para o app inteiro (Painel e Desempenho). Assim as duas telas
 * mostram a mesma fonte, o mesmo fallback e o mesmo valor, e ao trocar de aba o último valor
 * continua na tela em vez de recomeçar. A varredura só roda enquanto alguma tela usa o dado.
 */
export function TemperatureProvider({ children }: { children: ReactNode }) {
  const [temp, setTemp] = useState<TemperatureDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [users, setUsers] = useState(0);
  const subscribe = useRef(() => {
    setUsers((n) => n + 1);
    return () => setUsers((n) => n - 1);
  });

  useEffect(() => {
    if (users === 0) return;
    let alive = true;
    let timer = 0;
    // Cada leitura decide quando vem a próxima: rápido com driver/memória compartilhada, lento com WMI.
    const load = async () => {
      let next = SLOW_MS;
      if (!document.hidden) {
        const r = await commands.temperatures();
        if (!alive) return;
        if (r.status === "ok") {
          setTemp(r.data);
          setError(null);
          next = refreshMs(r.data);
        } else {
          setError(r.error);
        }
      }
      timer = window.setTimeout(() => void load(), next);
    };
    void load();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [users > 0]); // eslint-disable-line react-hooks/exhaustive-deps

  const value = useMemo(() => ({ temp, error, subscribe: subscribe.current }), [temp, error]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

/** Temperatura compartilhada. Chamar o hook já liga a leitura enquanto a tela estiver aberta. */
export function useTemperature(): { temp: TemperatureDto | null; error: string | null } {
  const { temp, error, subscribe } = useContext(Ctx);
  useEffect(() => subscribe(), [subscribe]);
  return { temp, error };
}

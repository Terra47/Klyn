import { useEffect, useRef, useState } from "react";
import { easeInOut3 } from "../brand/intro";

/** Duração da transição entre duas leituras (a leitura chega a cada ~1 s). */
export const SMOOTH_MS = 700;

type Num = number | null;

/**
 * Devolve os valores suavizados: a cada nova leitura, cada número sobe ou desce até o novo valor
 * com easing, em vez de pular. `null` (sem leitura) aparece na hora e nunca é interpolado.
 * A suavização não segue "Reduzir movimento": é só a troca de um número, sem deslocar nada na tela.
 */
export function useSmoothedValues(target: readonly Num[], ms = SMOOTH_MS): Num[] {
  const [shown, setShown] = useState<Num[]>(() => [...target]);
  const current = useRef<Num[]>([...target]);
  const key = target.join("|");

  useEffect(() => {
    const from = current.current;
    const to = [...target];
    const startedAt = performance.now();
    let raf = 0;
    let lastDraw = -Infinity;
    const tick = (now: number) => {
      const done = now - startedAt >= ms || document.visibilityState !== "visible";
      // Máximo de ~30 quadros por segundo: o olho não distingue e o Painel não redesenha 60 vezes.
      if (!done && now - lastDraw < 33) {
        raf = requestAnimationFrame(tick);
        return;
      }
      lastDraw = now;
      const u = done ? 1 : easeInOut3(Math.min(1, (now - startedAt) / ms));
      const next = to.map((b, i) => {
        const a = from[i];
        if (b === null || a == null || a === b) return b;
        return a + (b - a) * u;
      });
      current.current = next;
      setShown(next);
      if (u < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
    // `key` representa o conteúdo de `target`
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, ms]);

  return shown;
}

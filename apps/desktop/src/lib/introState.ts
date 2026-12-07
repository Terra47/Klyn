import { useSyncExternalStore } from "react";
import { effectiveIntroMode } from "./introSetting";

/**
 * Enquanto a intro roda, o disco do Painel fica escondido (a intro o desenha por cima e o entrega
 * no mesmo lugar). Decidido na primeira leitura do módulo: assim o disco real nunca pisca antes da intro.
 */
let active = typeof window !== "undefined" && effectiveIntroMode() !== "off";
const listeners = new Set<() => void>();

export function isIntroActive(): boolean {
  return active;
}

export function finishIntro(): void {
  if (!active) return;
  active = false;
  listeners.forEach((l) => l());
}

export function useIntroActive(): boolean {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => active,
  );
}

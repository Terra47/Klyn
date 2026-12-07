import { useSyncExternalStore } from "react";
import { effectiveIntroMode, explicitIntroMode, prefersReducedMotion } from "./introSetting";

/**
 * Enquanto a intro roda, o disco do Painel fica escondido (a intro o desenha por cima e o entrega
 * no mesmo lugar). Decidido na primeira leitura do módulo: assim o disco real nunca pisca antes da intro.
 */
let active = typeof window !== "undefined" && effectiveIntroMode() !== "off";
/** Registro do que a intro fez, legível em `window.__klynIntro` (diagnóstico e teste de ponta a ponta). */
export const introLog = {
  mode: typeof window !== "undefined" ? effectiveIntroMode() : "off",
  explicit: typeof window !== "undefined" ? explicitIntroMode() : null,
  reducedMotion: typeof window !== "undefined" ? prefersReducedMotion() : false,
  started: null as number | null,
  finished: null as number | null,
};
if (typeof window !== "undefined")
  (window as unknown as { __klynIntro: unknown }).__klynIntro = introLog;

const listeners = new Set<() => void>();

export function isIntroActive(): boolean {
  return active;
}

export function finishIntro(): void {
  if (!active) return;
  active = false;
  introLog.finished = performance.now();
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

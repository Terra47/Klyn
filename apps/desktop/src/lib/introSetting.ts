export const INTRO_MODES = ["full", "short", "off"] as const;
export type IntroMode = (typeof INTRO_MODES)[number];

const STORAGE_KEY = "klyn.intro";

export function savedIntroMode(): IntroMode {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved && (INTRO_MODES as readonly string[]).includes(saved)) return saved as IntroMode;
  } catch {
    // sem armazenamento: usa a intro completa
  }
  return "full";
}

export function setIntroMode(mode: IntroMode): void {
  try {
    localStorage.setItem(STORAGE_KEY, mode);
  } catch {
    // preferência não persistida; vale na próxima abertura só se o armazenamento voltar
  }
}

/** "Reduzir movimento" do Windows chega ao WebView como prefers-reduced-motion. */
export function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/** O modo que de fato roda: movimento reduzido desliga a intro, qualquer que seja a escolha. */
export function effectiveIntroMode(): IntroMode {
  return prefersReducedMotion() ? "off" : savedIntroMode();
}

export const INTRO_MODES = ["full", "short", "off"] as const;
export type IntroMode = (typeof INTRO_MODES)[number];

const STORAGE_KEY = "klyn.intro";

/** A escolha feita pela pessoa nas Configurações; null enquanto ela nunca escolheu. */
export function explicitIntroMode(): IntroMode | null {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved && (INTRO_MODES as readonly string[]).includes(saved)) return saved as IntroMode;
  } catch {
    // sem armazenamento: vale o padrão
  }
  return null;
}

/** O que as Configurações mostram: a escolha da pessoa ou, sem escolha, a intro completa. */
export function savedIntroMode(): IntroMode {
  return explicitIntroMode() ?? "full";
}

export function setIntroMode(mode: IntroMode): void {
  try {
    localStorage.setItem(STORAGE_KEY, mode);
  } catch {
    // preferência não persistida; vale na próxima abertura só se o armazenamento voltar
  }
}

/** O Windows informa "Reduzir movimento" (ou animações desligadas) como prefers-reduced-motion. */
export function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/**
 * O modo que roda: a escolha da pessoa ou, sem escolha, a intro completa. Não segue o Windows:
 * muita gente deixa as animações do sistema desligadas por desempenho e a abertura é parte da identidade
 * do app. Quem não quer a intro escolhe "Desligada" nas Configurações (e um clique ou tecla a pula).
 */
export function effectiveIntroMode(): IntroMode {
  return explicitIntroMode() ?? "full";
}

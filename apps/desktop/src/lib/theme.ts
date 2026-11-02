export const THEMES = ["system", "dark", "light"] as const;
export type Theme = (typeof THEMES)[number];

const STORAGE_KEY = "klyn.theme";

export function savedTheme(): Theme {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved && (THEMES as readonly string[]).includes(saved)) return saved as Theme;
  } catch {
    // sem armazenamento: usa o tema padrão (escuro)
  }
  return "dark";
}

/** Aplica o tema no documento. "system" segue prefers-color-scheme; o padrão sem escolha salva é o escuro. */
export function applyTheme(theme: Theme): void {
  const light =
    theme === "light" ||
    (theme === "system" && window.matchMedia("(prefers-color-scheme: light)").matches);
  document.documentElement.dataset.theme = light ? "light" : "dark";
}

export function setTheme(theme: Theme): void {
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // preferência não persistida; vale nesta sessão
  }
  applyTheme(theme);
}

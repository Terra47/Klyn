import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import { isLinux } from "../lib/platform";
import { en } from "./locales/en";
import { linuxEn } from "./locales/linux.en";
import { linuxPtBR } from "./locales/linux.pt-BR";
import { ptBR } from "./locales/pt-BR";

export const LANGUAGES = ["pt-BR", "en"] as const;
export type Language = (typeof LANGUAGES)[number];

const STORAGE_KEY = "klyn.language";

/** Idioma salvo, ou o do sistema se suportado, ou pt-BR. */
export function initialLanguage(): Language {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved && (LANGUAGES as readonly string[]).includes(saved)) return saved as Language;
  } catch {
    // armazenamento indisponível: segue para o idioma do sistema
  }
  return navigator.language.toLowerCase().startsWith("en") ? "en" : "pt-BR";
}

export function setLanguage(language: Language): void {
  try {
    localStorage.setItem(STORAGE_KEY, language);
  } catch {
    // preferência não persistida; a troca vale nesta sessão
  }
  document.documentElement.lang = language;
  void i18n.changeLanguage(language);
}

type Tree = { [key: string]: string | Tree };

/** Une `over` sobre `base` sem alterar nenhum dos dois; chaves de `over` vencem. */
export function mergeMessages(base: Tree, over: Tree): Tree {
  const out: Tree = { ...base };
  for (const [key, value] of Object.entries(over)) {
    const current = out[key];
    out[key] =
      typeof value === "object" && typeof current === "object"
        ? mergeMessages(current, value)
        : value;
  }
  return out;
}

const linux = isLinux();
const ptMessages = linux ? mergeMessages(ptBR as Tree, linuxPtBR) : ptBR;
const enMessages = linux ? mergeMessages(en as unknown as Tree, linuxEn) : en;

void i18n.use(initReactI18next).init({
  resources: { "pt-BR": { translation: ptMessages }, en: { translation: enMessages } },
  lng: initialLanguage(),
  fallbackLng: "pt-BR",
  interpolation: { escapeValue: false },
});
document.documentElement.lang = i18n.language;

export default i18n;

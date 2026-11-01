import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import { en } from "./locales/en";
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

void i18n.use(initReactI18next).init({
  resources: { "pt-BR": { translation: ptBR }, en: { translation: en } },
  lng: initialLanguage(),
  fallbackLng: "pt-BR",
  interpolation: { escapeValue: false },
});
document.documentElement.lang = i18n.language;

export default i18n;

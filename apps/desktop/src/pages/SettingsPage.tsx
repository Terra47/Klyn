import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { LANGUAGES, setLanguage, type Language } from "../i18n";
import { savedTheme, setTheme, THEMES, type Theme } from "../lib/theme";

const fieldClass = "rounded-md border border-border bg-surface px-3 py-2 text-sm text-text";

export function SettingsPage() {
  const { t, i18n } = useTranslation();
  const [theme, setThemeState] = useState<Theme>(savedTheme);

  return (
    <section className="flex flex-col gap-6">
      <h1 className="text-xl font-semibold tracking-tight">{t("settings.title")}</h1>

      <label className="flex max-w-xs flex-col gap-2 text-sm">
        <span className="text-muted">{t("settings.language")}</span>
        <select
          className={fieldClass}
          value={i18n.language}
          onChange={(e) => setLanguage(e.target.value as Language)}
        >
          {LANGUAGES.map((l) => (
            <option key={l} value={l}>
              {t(`settings.languages.${l}`)}
            </option>
          ))}
        </select>
      </label>

      <label className="flex max-w-xs flex-col gap-2 text-sm">
        <span className="text-muted">{t("settings.theme")}</span>
        <select
          className={fieldClass}
          value={theme}
          onChange={(e) => {
            const next = e.target.value as Theme;
            setThemeState(next);
            setTheme(next);
          }}
        >
          {THEMES.map((th) => (
            <option key={th} value={th}>
              {t(`settings.themes.${th}`)}
            </option>
          ))}
        </select>
      </label>

      <div className="flex flex-col gap-1 text-sm">
        <Link to="/componentes" className="w-fit text-accent underline underline-offset-4">
          {t("gallery.open")}
        </Link>
        <span className="text-muted">{t("gallery.openHelp")}</span>
      </div>
    </section>
  );
}

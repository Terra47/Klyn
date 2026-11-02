import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { LanguageSelect } from "../components/LanguageSelect";
import { ThemeToggle } from "../components/ThemeToggle";

export function SettingsPage() {
  const { t } = useTranslation();
  return (
    <section className="flex flex-col gap-6">
      <h1 className="text-2xl font-semibold tracking-tight">{t("settings.title")}</h1>

      <div className="max-w-xs">
        <LanguageSelect />
      </div>

      <div className="flex max-w-xs flex-col gap-2 text-sm">
        <span className="text-muted">{t("settings.theme")}</span>
        <ThemeToggle iconOnly={false} />
      </div>

      <div className="flex flex-col gap-1 text-sm">
        <Link to="/componentes" className="w-fit text-text underline underline-offset-4">
          {t("gallery.open")}
        </Link>
        <span className="text-muted">{t("gallery.openHelp")}</span>
      </div>
    </section>
  );
}

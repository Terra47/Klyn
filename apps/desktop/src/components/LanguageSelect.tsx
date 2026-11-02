import { Globe } from "lucide-react";
import { useTranslation } from "react-i18next";
import { LANGUAGES, setLanguage, type Language } from "../i18n";
import { Select } from "./ui/Select";

export function LanguageSelect({ hideLabel = false }: { hideLabel?: boolean }) {
  const { t, i18n } = useTranslation();
  return (
    <Select
      label={t("settings.language")}
      hideLabel={hideLabel}
      icon={<Globe aria-hidden="true" size={16} />}
      value={i18n.language}
      onValueChange={(v) => setLanguage(v as Language)}
      options={LANGUAGES.map((l) => ({
        value: l,
        label: t(`settings.languages.${l}`),
        hint: l === "pt-BR" ? "PT" : "EN",
      }))}
    />
  );
}

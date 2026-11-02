import { Monitor, Moon, Sun } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { savedTheme, setTheme, type Theme } from "../lib/theme";
import { SegmentedControl } from "./ui/SegmentedControl";

export function ThemeToggle({ iconOnly = true }: { iconOnly?: boolean }) {
  const { t } = useTranslation();
  const [theme, setThemeState] = useState<Theme>(savedTheme);
  return (
    <SegmentedControl<Theme>
      label={t("settings.theme")}
      iconOnly={iconOnly}
      value={theme}
      onValueChange={(next) => {
        setThemeState(next);
        setTheme(next);
      }}
      options={[
        {
          value: "light",
          label: t("settings.themes.light"),
          icon: <Sun aria-hidden="true" size={16} />,
        },
        {
          value: "dark",
          label: t("settings.themes.dark"),
          icon: <Moon aria-hidden="true" size={16} />,
        },
        {
          value: "system",
          label: t("settings.themes.system"),
          icon: <Monitor aria-hidden="true" size={16} />,
        },
      ]}
    />
  );
}

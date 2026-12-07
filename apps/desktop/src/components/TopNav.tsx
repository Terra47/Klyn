import { Link } from "@tanstack/react-router";
import { Settings } from "lucide-react";
import { useTranslation } from "react-i18next";
import { MODULES, SETTINGS } from "../modules";
import { Logo } from "./Logo";

const tabClass =
  "relative py-5 text-sm text-muted transition-colors hover:text-text " +
  "after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-transparent " +
  "aria-[current=page]:text-text aria-[current=page]:after:bg-accent";

/** Menu superior. No lugar da barra lateral, o disco fica com a tela inteira. */
export function TopNav() {
  const { t } = useTranslation();
  return (
    <header className="flex h-16 shrink-0 items-center gap-10 border-b border-border px-8">
      <Link to="/" aria-label="Klyn" className="rounded-md">
        <Logo variant="full" />
      </Link>
      <nav aria-label={t("nav.label")} className="flex flex-1 items-center gap-6">
        {MODULES.map(({ id, path }) => (
          <Link
            key={id}
            to={path}
            className={tabClass}
            activeProps={{ "aria-current": "page" as const }}
            activeOptions={{ exact: path === "/" }}
          >
            {t(`modules.${id}.name`)}
          </Link>
        ))}
      </nav>
      <Link
        to={SETTINGS.path}
        aria-label={t("settings.title")}
        title={t("settings.title")}
        className="rounded-md p-2 text-muted transition-colors hover:text-text aria-[current=page]:text-text"
        activeProps={{ "aria-current": "page" as const }}
      >
        <Settings size={18} aria-hidden />
      </Link>
    </header>
  );
}

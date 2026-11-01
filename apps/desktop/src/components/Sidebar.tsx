import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { MODULES, SETTINGS } from "../modules";
import { Logo } from "./Logo";

const linkClass =
  "flex items-center gap-3 rounded-md px-3 py-2 text-sm text-muted transition-colors " +
  "hover:bg-surface-2 hover:text-text";
const activeClass = "bg-surface-2 text-text";

export function Sidebar() {
  const { t } = useTranslation();
  return (
    <aside className="flex w-56 shrink-0 flex-col gap-6 border-r border-border bg-surface p-4">
      <div className="px-3 pt-1">
        <Logo />
      </div>
      <nav aria-label={t("nav.label")} className="flex flex-1 flex-col gap-1">
        {MODULES.map(({ id, path, icon: Icon }) => (
          <Link
            key={id}
            to={path}
            className={linkClass}
            activeProps={{ className: activeClass, "aria-current": "page" }}
            activeOptions={{ exact: path === "/" }}
          >
            <Icon aria-hidden="true" size={18} />
            {t(`modules.${id}.name`)}
          </Link>
        ))}
        <div className="mt-auto" />
        <Link
          to={SETTINGS.path}
          className={linkClass}
          activeProps={{ className: activeClass, "aria-current": "page" }}
        >
          <SETTINGS.icon aria-hidden="true" size={18} />
          {t("settings.title")}
        </Link>
      </nav>
    </aside>
  );
}

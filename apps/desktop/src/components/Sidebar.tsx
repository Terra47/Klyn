import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { MODULES, SETTINGS } from "../modules";
import { LanguageSelect } from "./LanguageSelect";
import { Logo } from "./Logo";
import { ThemeToggle } from "./ThemeToggle";

const linkClass =
  "group flex items-center gap-3 rounded-lg px-2 py-2 text-sm text-muted transition-colors " +
  "hover:bg-surface-2 hover:text-text";

function NavIcon({
  icon: Icon,
}: {
  icon: React.ComponentType<{ size?: number; "aria-hidden"?: boolean }>;
}) {
  // O ícone ativo vira um quadrado invertido (branco no escuro, preto no claro).
  return (
    <span className="flex h-8 w-8 items-center justify-center rounded-md group-aria-[current=page]:bg-accent group-aria-[current=page]:text-accent-fg">
      <Icon size={18} aria-hidden />
    </span>
  );
}

export function Sidebar() {
  const { t } = useTranslation();
  const activeProps = { className: "bg-surface-2 text-text", "aria-current": "page" as const };
  return (
    <aside className="flex w-64 shrink-0 flex-col border-r border-border bg-surface">
      <div className="px-5 pb-4 pt-6">
        <Logo variant="wordmark" />
      </div>
      <nav aria-label={t("nav.label")} className="flex flex-1 flex-col gap-1 overflow-auto px-3">
        {MODULES.map(({ id, path, icon }) => (
          <Link
            key={id}
            to={path}
            className={linkClass}
            activeProps={activeProps}
            activeOptions={{ exact: path === "/" }}
          >
            <NavIcon icon={icon} />
            {t(`modules.${id}.name`)}
          </Link>
        ))}
        <div className="mt-auto" />
        <Link to={SETTINGS.path} className={linkClass} activeProps={activeProps}>
          <NavIcon icon={SETTINGS.icon} />
          {t("settings.title")}
        </Link>
      </nav>
      <div className="flex flex-col gap-3 border-t border-border p-4">
        <ThemeToggle />
        <LanguageSelect hideLabel />
        <p className="px-1 text-xs text-muted">v{__APP_VERSION__}</p>
      </div>
    </aside>
  );
}

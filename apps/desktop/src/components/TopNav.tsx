import { Link, useRouterState } from "@tanstack/react-router";
import { useLayoutEffect, useRef, useState } from "react";
import { Settings } from "lucide-react";
import { useTranslation } from "react-i18next";
import { MODULES, SETTINGS } from "../modules";
import { Logo } from "./Logo";
import { WindowControls } from "./WindowControls";

const tabClass =
  "relative py-5 text-sm text-muted transition-colors hover:text-text aria-[current=page]:text-text";

/** Menu superior. No lugar da barra lateral, o disco fica com a tela inteira. */
export function TopNav() {
  const { t } = useTranslation();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const nav = useRef<HTMLElement>(null);
  const [bar, setBar] = useState<{ left: number; width: number } | null>(null);
  const [ready, setReady] = useState(false);

  // A barra que marca a página atual desliza até a aba nova, acompanhando a largura dela.
  useLayoutEffect(() => {
    const measure = () => {
      const el = nav.current?.querySelector<HTMLElement>('[aria-current="page"]');
      setBar(el ? { left: el.offsetLeft, width: el.offsetWidth } : null);
    };
    measure();
    // Só liga a transição depois da primeira medida: a barra nasce no lugar, sem deslizar do zero.
    const id = requestAnimationFrame(() => setReady(true));
    window.addEventListener("resize", measure);
    return () => {
      cancelAnimationFrame(id);
      window.removeEventListener("resize", measure);
    };
  }, [pathname, t]);
  return (
    <header
      data-tauri-drag-region
      className="flex h-16 shrink-0 items-center gap-10 border-b border-border px-8"
    >
      <Link to="/" aria-label="Klyn" className="rounded-md">
        <Logo variant="full" />
      </Link>
      <nav
        ref={nav}
        data-tauri-drag-region
        aria-label={t("nav.label")}
        className="relative flex flex-1 items-center gap-6 self-stretch"
      >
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
        {bar && (
          <span
            aria-hidden
            className="pointer-events-none absolute -bottom-px left-0 h-0.5 bg-accent"
            style={{
              width: bar.width,
              transform: `translateX(${bar.left}px)`,
              transition: ready
                ? "transform 380ms cubic-bezier(0.65, 0, 0.35, 1), width 380ms cubic-bezier(0.65, 0, 0.35, 1)"
                : "none",
            }}
          />
        )}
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
      <WindowControls />
    </header>
  );
}

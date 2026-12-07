import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, Copy, X } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

/** Janela do Tauri, ou null fora dele (testes e navegador). */
function appWindow() {
  try {
    return getCurrentWindow();
  } catch {
    return null;
  }
}

const base =
  "flex h-16 w-12 items-center justify-center text-muted transition-colors hover:bg-surface-2 hover:text-text";

/**
 * Botões da janela. A barra de título do Windows não dá para deixar sempre preta (no Windows 10 ela
 * fica cinza sem foco), então o Klyn desenha a sua no menu superior, com os mesmos botões.
 */
export function WindowControls() {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const w = appWindow();
    if (!w) return;
    let off: (() => void) | undefined;
    const sync = () => void w.isMaximized().then(setMaximized, () => {});
    sync();
    void w.onResized(sync).then(
      (fn) => (off = fn),
      () => {},
    );
    return () => off?.();
  }, []);

  const w = appWindow();
  if (!w) return null;
  return (
    <div className="-mr-8 flex items-stretch">
      <span aria-hidden className="my-auto mr-2 h-5 w-px bg-border" />
      <button
        type="button"
        className={base}
        aria-label={t("window.minimize")}
        onClick={() => void w.minimize()}
      >
        <Minus size={16} aria-hidden />
      </button>
      <button
        type="button"
        className={base}
        aria-label={maximized ? t("window.restore") : t("window.maximize")}
        onClick={() => void w.toggleMaximize()}
      >
        {maximized ? <Copy size={13} aria-hidden /> : <Square size={13} aria-hidden />}
      </button>
      <button
        type="button"
        className={`${base} hover:bg-text hover:text-bg`}
        aria-label={t("window.close")}
        onClick={() => void w.close()}
      >
        <X size={16} aria-hidden />
      </button>
    </div>
  );
}

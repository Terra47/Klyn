import * as Dialog from "@radix-ui/react-dialog";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { Button } from "./ui/Button";

/** Evento enviado pelo núcleo quando o X é clicado antes de o aviso ser visto. */
const CLOSE_NOTICE_EVENT = "klyn-close-notice";

/**
 * Mantém o ícone da bandeja com o idioma da interface e explica, na primeira vez que o X é
 * clicado, que o Klyn continua em segundo plano (e como sair de verdade).
 */
export function BackgroundGuard() {
  const { t, i18n } = useTranslation();
  const [open, setOpen] = useState(false);

  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    void listen(CLOSE_NOTICE_EVENT, () => setOpen(true)).then(
      (fn) => {
        if (gone) fn();
        else off = fn;
      },
      () => {},
    );
    return () => {
      gone = true;
      off?.();
    };
  }, []);

  useEffect(() => {
    void commands
      .setTrayLabels(t("background.trayOpen"), t("background.trayQuit"), t("background.trayTip"))
      .catch(() => {});
  }, [t, i18n.language]);

  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/60" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 w-[30rem] max-w-[90vw] -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-surface p-6 shadow-[var(--shadow-md)]">
          <Dialog.Title className="text-lg font-semibold">{t("background.title")}</Dialog.Title>
          <Dialog.Description className="mt-2 text-sm text-muted">
            {t("background.body")}
          </Dialog.Description>
          <p className="mt-3 text-sm text-muted">{t("background.howToQuit")}</p>
          <div className="mt-6 flex flex-wrap justify-end gap-3">
            <Dialog.Close asChild>
              <Button variant="secondary">{t("background.cancel")}</Button>
            </Dialog.Close>
            <Button variant="secondary" onClick={() => void commands.quitApp()}>
              {t("background.quit")}
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setOpen(false);
                void commands.hideToTray(true);
              }}
            >
              {t("background.keep")}
            </Button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

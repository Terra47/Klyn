import * as Dialog from "@radix-ui/react-dialog";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import type { FocusSummaryDto_Serialize as Summary } from "../bindings";
import { formatBytes } from "../format";
import { useFocus } from "../lib/useFocus";
import { Button } from "./ui/Button";

const SEEN_KEY = "klyn.focusSummarySeen";

function readSeen(): number {
  try {
    return Number(localStorage.getItem(SEEN_KEY) ?? 0);
  } catch {
    return 0;
  }
}

function minutes(seconds: number): number {
  return Math.max(1, Math.round(seconds / 60));
}

function SummaryDialog({ summary, onClose }: { summary: Summary; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const standby =
    summary.standby === "none"
      ? null
      : summary.standby === "purged"
        ? t("focus.summary.standbyPurged")
        : t("focus.summary.standbyRefused", { reason: summary.standby });
  return (
    <Dialog.Root open onOpenChange={(v) => !v && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/60" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 w-[28rem] max-w-[90vw] -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-surface p-6 shadow-[var(--shadow-md)]">
          <Dialog.Title className="text-lg font-semibold">{t("focus.summary.title")}</Dialog.Title>
          <Dialog.Description className="mt-1 text-sm text-muted">
            {summary.auto ? t("focus.summary.auto") : t("focus.summary.manual")}
          </Dialog.Description>
          <ul className="mt-4 flex flex-col gap-1 text-sm">
            <li>{t("focus.summary.time", { minutes: minutes(summary.durationSeconds ?? 0) })}</li>
            <li>{t("focus.summary.adjusted", { count: summary.adjusted })}</li>
            <li>
              {t("focus.summary.restored", {
                ok: summary.restored,
                bad: summary.notRestored,
              })}
            </li>
            {summary.powerPlanRestored && <li>{t("focus.summary.plan")}</li>}
            {summary.trimmed > 0 && (
              <li>{t("focus.summary.trimmed", { count: summary.trimmed })}</li>
            )}
            {standby && <li>{standby}</li>}
            {summary.freedBytes != null && summary.trimmed > 0 && (
              <li>
                {summary.freedBytes > 0
                  ? t("focus.summary.freed", {
                      size: formatBytes(summary.freedBytes, i18n.language),
                    })
                  : t("focus.summary.freedNone")}
              </li>
            )}
          </ul>
          <div className="mt-5 flex justify-end">
            <Button onClick={onClose}>{t("focus.summary.close")}</Button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/** Botão do Painel: liga e desliga o Modo Foco e mostra o resumo da sessão ao desligar. */
export function FocusControl() {
  const { t } = useTranslation();
  const { focus, error, start, stop } = useFocus();
  const [summary, setSummary] = useState<Summary | null>(null);

  useEffect(() => {
    const last = focus?.last;
    if (last && (last.endedMs ?? 0) > readSeen()) setSummary(last);
  }, [focus?.last]);

  function closeSummary() {
    try {
      localStorage.setItem(SEEN_KEY, String(summary?.endedMs ?? 0));
    } catch {
      /* sem armazenamento: o resumo pode reaparecer, sem prejuízo */
    }
    setSummary(null);
  }

  if (!focus?.supported) return null;
  const active = focus.active;
  return (
    <>
      <Button
        variant={active ? "primary" : "secondary"}
        aria-pressed={active != null}
        onClick={() => void (active ? stop() : start())}
      >
        {active ? t("focus.on") : t("focus.off")}
      </Button>
      {error && (
        <span role="alert" className="text-xs">
          {error}
        </span>
      )}
      {summary && <SummaryDialog summary={summary} onClose={closeSummary} />}
    </>
  );
}

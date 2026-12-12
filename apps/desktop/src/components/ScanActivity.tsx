import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ScanStatusDto } from "../bindings";
import { formatBytes, formatCount } from "../format";
import { Button } from "./ui/Button";
import { useToast } from "./ui/Toast";

export const SCAN_STARTED_EVENT = "klyn-scan-started";
export const SCAN_FINISHED_EVENT = "klyn-scan-finished";

type Finished = { cancelled: boolean; failed: boolean; files: number | null; bytes: number | null };

function clock(ms: number | null | undefined): string {
  const s = Math.round((ms ?? 0) / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/**
 * Andamento da varredura no canto da tela, em qualquer página, e aviso ao terminar: um toast no app
 * e uma notificação do Windows (útil quando a janela está minimizada ou na bandeja).
 */
export function ScanActivity() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const toast = useToast();
  const [status, setStatus] = useState<ScanStatusDto | null>(null);
  const [running, setRunning] = useState(false);
  const tRef = useRef(t);
  tRef.current = t;

  const refresh = useCallback(async () => {
    const r = await commands.scanActivity();
    if (r.status === "ok") {
      setStatus(r.data);
      setRunning(r.data.running);
    }
  }, []);

  useEffect(() => {
    void refresh();
    const offs: Array<() => void> = [];
    let alive = true;
    const keep = (p: Promise<() => void>) =>
      void p.then((off) => {
        if (alive) offs.push(off);
        else off();
      });
    keep(
      listen(SCAN_STARTED_EVENT, () => {
        setRunning(true);
        void refresh();
      }),
    );
    keep(
      listen<Finished>(SCAN_FINISHED_EVENT, (e) => {
        setRunning(false);
        setStatus(null);
        const f = e.payload;
        const tt = tRef.current;
        const title = f.failed
          ? tt("scan.notify.failedTitle")
          : f.cancelled
            ? tt("scan.notify.cancelledTitle")
            : tt("scan.notify.doneTitle");
        const body = f.failed
          ? tt("scan.notify.failedBody")
          : tt("scan.notify.doneBody", {
              size: formatBytes(f.bytes ?? 0, locale),
              files: formatCount(f.files ?? 0, locale),
            });
        toast(f.failed ? "failure" : f.cancelled ? "partial" : "success", `${title}. ${body}`);
        void commands.notifyWindows(title, body);
      }),
    );
    return () => {
      alive = false;
      offs.forEach((off) => off());
    };
  }, [refresh, toast, locale]);

  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void refresh();
    }, 1000);
    return () => window.clearInterval(timer);
  }, [running, refresh]);

  if (!running || !status) return null;
  const hashing = status.phase === "hashing";
  const total = status.groupsTotal ?? 0;
  const pct = hashing && total > 0 ? Math.min(100, ((status.groupsDone ?? 0) / total) * 100) : null;

  return (
    <aside
      aria-label={t("scan.notify.running")}
      className="klyn-rise fixed bottom-4 left-4 z-40 flex w-72 flex-col gap-2 rounded-md border border-border bg-surface p-3 text-sm shadow-[var(--shadow-md)]"
    >
      <p className="font-medium">{t("scan.notify.running")}</p>
      <p className="text-xs text-muted" aria-live="polite">
        {status.paused
          ? t("scan.paused")
          : hashing
            ? t("scan.hashing", {
                done: formatCount(status.groupsDone ?? 0, locale),
                total: formatCount(total, locale),
              })
            : t("scan.walking", {
                files: formatCount(status.filesSeen ?? 0, locale),
                size: formatBytes(status.bytesSeen ?? 0, locale),
              })}{" "}
        {clock(status.elapsedMs)}
      </p>
      {pct !== null && (
        <div
          className="h-1 w-full overflow-hidden rounded-full bg-border"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(pct)}
          aria-label={t("scan.notify.running")}
        >
          <div className="h-full bg-text" style={{ width: `${pct}%` }} />
        </div>
      )}
      <div className="flex gap-2">
        <Button
          variant="ghost"
          className="px-2 py-1 text-xs"
          onClick={() => void commands.pauseFullScan(!status.paused).then(() => refresh())}
        >
          {status.paused ? t("scan.resume") : t("scan.pause")}
        </Button>
        <Button
          variant="ghost"
          className="px-2 py-1 text-xs"
          onClick={() => void commands.cancelFullScan()}
        >
          {t("storage.cancel")}
        </Button>
      </div>
    </aside>
  );
}

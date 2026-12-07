import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { Button } from "../components/ui/Button";
import { buildReport } from "./report";

/** Junta o que as outras ferramentas mostram num relatório de texto que a pessoa copia ou salva. */
export function ReportPanel() {
  const { t } = useTranslation();
  const [text, setText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  const generate = async () => {
    setBusy(true);
    setNote(null);
    const [hw, disks, battery, events] = await Promise.all([
      commands.getHardware(),
      commands.getDiskHealth(),
      commands.getBattery(),
      commands.getCriticalEvents(),
    ]);
    setBusy(false);
    setText(
      buildReport(
        {
          hardware: hw.status === "ok" ? hw.data : null,
          disks: disks.status === "ok" ? disks.data : null,
          battery: battery.status === "ok" ? battery.data : undefined,
          events: events.status === "ok" ? events.data : null,
        },
        t as never,
        new Date(),
      ),
    );
  };

  const copy = async () => {
    if (text === null) return;
    try {
      await navigator.clipboard.writeText(text);
      setNote(t("report.copied"));
    } catch {
      setNote(t("report.copyFailed"));
    }
  };

  const save = () => {
    if (text === null) return;
    const url = URL.createObjectURL(new Blob([text], { type: "text/markdown;charset=utf-8" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = "klyn-relatorio.md";
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <section aria-labelledby="relatorio" className="rounded-lg border border-border bg-surface p-5">
      <h2 id="relatorio" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("report.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("report.intro")}</p>
      <Button className="mt-3" variant="secondary" disabled={busy} onClick={() => void generate()}>
        {busy ? t("report.generating") : t("report.generate")}
      </Button>
      {text !== null && (
        <>
          <pre className="mt-4 max-h-80 overflow-auto whitespace-pre-wrap rounded border border-border p-3 text-xs">
            {text}
          </pre>
          <div className="mt-3 flex gap-2">
            <Button variant="secondary" onClick={() => void copy()}>
              {t("report.copy")}
            </Button>
            <Button variant="secondary" onClick={save}>
              {t("report.save")}
            </Button>
          </div>
          {note && (
            <p role="status" className="mt-2 text-xs text-muted">
              {note}
            </p>
          )}
        </>
      )}
    </section>
  );
}

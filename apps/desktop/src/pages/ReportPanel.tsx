import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { Button } from "../components/ui/Button";
import { buildReport } from "./report";
import { compareReports, type Diff } from "../lib/reportCompare";
import { buildSummary } from "../lib/reportSummary";
import { useSnapshot } from "../lib/snapshot";
import { useToast } from "../components/ui/Toast";

const LAST_KEY = "klyn.lastReport";

function readLast(): string | null {
  try {
    return localStorage.getItem(LAST_KEY);
  } catch {
    return null;
  }
}

function writeLast(text: string) {
  try {
    localStorage.setItem(LAST_KEY, text);
  } catch {
    // Sem armazenamento local, só a comparação com arquivo continua disponível.
  }
}

/** Junta o que as outras ferramentas mostram num relatório de texto que a pessoa copia ou salva. */
export function ReportPanel() {
  const { t, i18n } = useTranslation();
  const toast = useToast();
  const { snapshot } = useSnapshot();
  const [text, setText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [diff, setDiff] = useState<Diff | null>(null);
  const [previous, setPrevious] = useState<string | null>(() => readLast());
  const fileRef = useRef<HTMLInputElement>(null);

  const generate = async () => {
    setBusy(true);
    setNote(null);
    const [hw, disks, battery, events, activity] = await Promise.all([
      commands.getHardware(),
      commands.getDiskHealth(),
      commands.getBattery(),
      commands.getCriticalEvents(),
      commands.recentActivity(200),
    ]);
    setBusy(false);
    const now = new Date();
    const report = buildReport(
      {
        hardware: hw.status === "ok" ? hw.data : null,
        disks: disks.status === "ok" ? disks.data : null,
        battery: battery.status === "ok" ? battery.data : undefined,
        events: events.status === "ok" ? events.data : null,
        summary: buildSummary(
          {
            snapshot,
            activity: activity.status === "ok" ? activity.data : null,
            nowMs: now.getTime(),
            locale: i18n.language,
          },
          t as never,
        ),
      },
      t as never,
      now,
      i18n.language,
    );
    // O relatório anterior fica guardado só neste app para a comparação "antes e depois".
    setPrevious(readLast());
    writeLast(report);
    setDiff(null);
    setText(report);
  };

  const compareWith = (before: string | null) => {
    if (text === null || before === null) return;
    setDiff(compareReports(before, text));
  };

  const compareFile = async (file: File | undefined) => {
    if (!file) return;
    compareWith(await file.text());
  };

  const copy = async () => {
    if (text === null) return;
    try {
      await navigator.clipboard.writeText(text);
      setNote(t("report.copied"));
      toast("success", t("report.copied"));
    } catch {
      setNote(t("report.copyFailed"));
      toast("failure", t("report.copyFailed"));
    }
  };

  const save = () => {
    if (text === null) return;
    const url = URL.createObjectURL(new Blob([text], { type: "text/markdown;charset=utf-8" }));
    const a = document.createElement("a");
    a.href = url;
    const name = `klyn-relatorio-${new Date().toISOString().slice(0, 10)}.md`;
    a.download = name;
    a.click();
    URL.revokeObjectURL(url);
    setNote(t("report.saved", { name }));
    toast("success", t("report.saved", { name }));
  };

  return (
    <section aria-labelledby="relatorio" className="border-t border-border pt-6">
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
          <div className="mt-4 flex flex-wrap items-center gap-2">
            <Button
              variant="secondary"
              disabled={previous === null}
              onClick={() => compareWith(previous)}
            >
              {t("report.compareLast")}
            </Button>
            <Button variant="secondary" onClick={() => fileRef.current?.click()}>
              {t("report.compareFile")}
            </Button>
            <input
              ref={fileRef}
              type="file"
              accept=".md,text/markdown,text/plain"
              className="hidden"
              onChange={(e) => {
                void compareFile(e.target.files?.[0]);
                e.target.value = "";
              }}
            />
            {previous === null && (
              <span className="text-xs text-muted">{t("report.noPrevious")}</span>
            )}
          </div>
          {diff && (
            <div className="mt-3 text-sm" aria-live="polite">
              {diff.added.length === 0 && diff.removed.length === 0 ? (
                <p>{t("report.noChanges")}</p>
              ) : (
                <ul className="flex flex-col gap-1">
                  {diff.removed.map((l, i) => (
                    <li key={`r${i}`} className="selectable text-muted line-through">
                      − {l.replace(/^[-\s]+/, "")}
                    </li>
                  ))}
                  {diff.added.map((l, i) => (
                    <li key={`a${i}`} className="selectable">
                      + {l.replace(/^[-\s]+/, "")}
                    </li>
                  ))}
                </ul>
              )}
              <p className="mt-2 text-xs text-muted">{t("report.compareNote")}</p>
            </div>
          )}
        </>
      )}
    </section>
  );
}

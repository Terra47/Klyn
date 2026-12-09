import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type ScanReportDto as Report,
  type ScanStatusDto as Status,
  type VolumeDto_Serialize,
} from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Select } from "../components/ui/Select";
import { TextField } from "../components/ui/TextField";
import { useFileCleanup } from "../lib/useFileCleanup";
import { scanSuggestions } from "../lib/scanSuggestions";
import { removePaths } from "../lib/scanReport";
import { formatBytes, formatCount, formatNumber } from "../format";
import { FileHitList, formatDate } from "./FileHitList";

type Mode = "quick" | "complete" | "disk" | "custom";
type View = "summary" | "files" | "folders" | "old" | "duplicates";

function seconds(ms: number | null | undefined): string {
  const s = Math.round((ms ?? 0) / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Cópias de um conjunto de duplicados: nunca deixa marcar todas, uma sempre fica. */
function DuplicateSets({
  report,
  onCleaned,
}: {
  report: Report;
  onCleaned: (removed: string[]) => void;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const cleanup = useFileCleanup((removed) => {
    setSelected(new Set());
    onCleaned(removed);
  });
  const sets = report.duplicates;
  const total = sets
    .flatMap((d) => d.copies)
    .filter((c) => selected.has(c.path))
    .reduce((n, c) => n + (sets.find((d) => d.copies.includes(c))?.sizeBytes ?? 0), 0);

  if (!report.duplicatesChecked)
    return <p className="text-sm text-muted">{t("scan.dupSkipped")}</p>;
  if (sets.length === 0) return <p className="text-sm text-muted">{t("scan.dupNone")}</p>;

  const toggle = (setIdx: number, path: string, on: boolean) =>
    setSelected((prev) => {
      const next = new Set(prev);
      const copies = sets[setIdx]?.copies ?? [];
      if (on) {
        const others = copies.filter((c) => c.path !== path && !next.has(c.path));
        if (others.length === 0) return prev; // uma cópia sempre fica
        next.add(path);
      } else next.delete(path);
      return next;
    });
  const keepOldest = () =>
    setSelected(
      new Set(
        sets.flatMap((d) =>
          d.copies
            .slice(1)
            .filter((c) => !c.blocked)
            .map((c) => c.path),
        ),
      ),
    );

  return (
    <div>
      <p className="text-xs text-muted">{t("scan.dupHint")}</p>
      <div className="mt-3 flex flex-wrap items-center gap-3">
        <Button variant="secondary" onClick={keepOldest}>
          {t("scan.dupKeepOldest")}
        </Button>
        <Button
          variant="secondary"
          disabled={selected.size === 0}
          onClick={() => setSelected(new Set())}
        >
          {t("search.clear")}
        </Button>
        <Button disabled={selected.size === 0} onClick={() => void cleanup.ask([...selected])}>
          {t("search.review", { count: selected.size, size: formatBytes(total, locale) })}
        </Button>
      </div>
      <ul className="mt-4 flex flex-col gap-5">
        {sets.map((d, i) => (
          <li key={d.copies[0]?.path ?? i}>
            <p className="text-sm">
              {t("scan.dupSet", {
                count: d.copies.length,
                size: formatBytes(d.sizeBytes ?? 0, locale),
                wasted: formatBytes(d.wastedBytes ?? 0, locale),
              })}
            </p>
            <ul className="mt-1 divide-y divide-border">
              {d.copies.map((c) => (
                <li key={c.path} className="flex items-start gap-3 py-1.5">
                  <Checkbox
                    label={c.path}
                    hideLabel
                    checked={selected.has(c.path)}
                    disabled={!!c.blocked}
                    onCheckedChange={(v) => toggle(i, c.path, v)}
                  />
                  <div className="min-w-0">
                    <p className="selectable truncate text-sm" title={c.path}>
                      {c.path}
                    </p>
                    <p className="text-xs text-muted">
                      {formatDate(c.modifiedMs, locale)}
                      {c.blocked ? ` · ${t(`search.blocked.${c.blocked}`)}` : ""}
                    </p>
                  </div>
                </li>
              ))}
            </ul>
          </li>
        ))}
      </ul>
      {cleanup.dialog}
    </div>
  );
}

/**
 * Escolhas da tela que sobrevivem a sair e voltar (o resultado em si fica no núcleo e no disco).
 * Vale enquanto o Klyn está aberto.
 */
const remembered: { mode: Mode; disk: string; custom: string; view: View } = {
  mode: "quick",
  disk: "",
  custom: "",
  view: "summary",
};

function whenDone(ms: number, locale: string): string {
  return new Date(ms).toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" });
}

export function ScanPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [mode, setModeState] = useState<Mode>(remembered.mode);
  const [volumes, setVolumes] = useState<VolumeDto_Serialize[]>([]);
  const [disk, setDiskState] = useState(remembered.disk);
  const [custom, setCustomState] = useState(remembered.custom);
  const [status, setStatus] = useState<Status | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [view, setViewState] = useState<View>(remembered.view);
  const [kindFilter, setKindFilter] = useState<string | null>(null);
  const setMode = (m: Mode) => {
    remembered.mode = m;
    setModeState(m);
  };
  const setDisk = (d: string) => {
    remembered.disk = d;
    setDiskState(d);
  };
  const setCustom = (c: string) => {
    remembered.custom = c;
    setCustomState(c);
  };
  const setView = (v: View) => {
    remembered.view = v;
    setViewState(v);
  };

  useEffect(() => {
    void commands.listVolumes().then((r) => {
      if (r.status === "ok") {
        setVolumes(r.data);
        if (!remembered.disk) setDisk(r.data[0]?.mount ?? "");
      }
    });
    void commands.fullScanStatus().then((r) => {
      if (r.status === "ok") setStatus(r.data);
    });
  }, []);

  const running = status?.running ?? false;
  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => {
      void commands.fullScanStatus().then((r) => {
        if (r.status === "ok") setStatus(r.data);
      });
    }, 500);
    return () => window.clearInterval(timer);
  }, [running]);

  const target = mode === "disk" ? disk : mode === "custom" ? custom.trim() : null;
  const canStart = !running && (mode === "quick" || mode === "complete" || !!target);

  async function start(redo?: { mode: Mode; target: string | null }) {
    setError(null);
    setView("summary");
    setStatus((s) => ({
      running: true,
      paused: false,
      phase: "walking",
      filesSeen: 0,
      bytesSeen: 0,
      groupsTotal: 0,
      groupsDone: 0,
      elapsedMs: 0,
      report: null,
      ...(s ? { report: null } : {}),
    }));
    const r = await commands.startFullScan(redo ?? { mode, target });
    if (r.status === "error") setError(r.error);
    const s = await commands.fullScanStatus();
    if (s.status === "ok") setStatus(s.data);
  }

  const report = running ? null : (status?.report ?? null);
  const suggestions = useMemo(
    () =>
      report
        ? scanSuggestions({
            kinds: report.byKind.map((k) => ({ kind: k.kind, bytes: k.bytes ?? 0 })),
            oldBytes: report.oldFiles.reduce((n, f) => n + (f.sizeBytes ?? 0), 0),
            oldCount: report.oldFiles.length,
            duplicateWasted: report.duplicates.reduce((n, d) => n + (d.wastedBytes ?? 0), 0),
            duplicateSets: report.duplicates.length,
            duplicatesChecked: report.duplicatesChecked,
          })
        : [],
    [report],
  );
  const maxKind = Math.max(1, ...(report?.byKind ?? []).map((k) => k.bytes ?? 0));
  /** Tira da lista o que acabou de ser limpo ou movido, sem varrer de novo, e guarda o resultado. */
  const applyRemoved = (removed: string[]) => {
    if (!report || removed.length === 0) return;
    const next = removePaths(report, removed);
    setStatus((s) => (s ? { ...s, report: next } : s));
    void commands.updateScanReport(next as Parameters<typeof commands.updateScanReport>[0]);
  };
  /** Varre de novo o mesmo que a varredura mostrada cobria. */
  const rescan = () => {
    if (!report) return;
    const m = report.mode as Mode;
    void start({
      mode: m,
      target: m === "disk" || m === "custom" ? (report.roots[0] ?? null) : null,
    });
  };

  return (
    <section aria-labelledby="varredura" className="flex flex-col gap-6">
      <div>
        <h2 id="varredura" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("scan.title")}
        </h2>
        <p className="mt-2 text-xs text-muted">{t("scan.intro")}</p>
      </div>
      <SegmentedControl
        label={t("scan.mode")}
        options={(["quick", "complete", "disk", "custom"] as const).map((m) => ({
          value: m,
          label: t(`scan.modes.${m}.name`),
        }))}
        value={mode}
        onValueChange={setMode}
      />
      <p className="text-sm text-muted">{t(`scan.modes.${mode}.what`)}</p>
      {mode === "disk" && (
        <Select
          label={t("scan.disk")}
          options={volumes.map((v) => ({ value: v.mount, label: v.mount }))}
          value={disk}
          onValueChange={setDisk}
        />
      )}
      {mode === "custom" && (
        <TextField
          label={t("search.folderPath")}
          value={custom}
          placeholder="D:\Jogos"
          onChange={(e) => setCustom(e.target.value)}
        />
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button disabled={!canStart} onClick={() => void start()}>
          {running ? t("scan.running") : t("scan.run")}
        </Button>
        {running && (
          <>
            <Button
              variant="secondary"
              onClick={() =>
                void commands
                  .pauseFullScan(!status?.paused)
                  .then(() =>
                    commands.fullScanStatus().then((r) => r.status === "ok" && setStatus(r.data)),
                  )
              }
            >
              {status?.paused ? t("scan.resume") : t("scan.pause")}
            </Button>
            <Button variant="secondary" onClick={() => void commands.cancelFullScan()}>
              {t("storage.cancel")}
            </Button>
          </>
        )}
      </div>
      {running && status && (
        <p className="text-sm" aria-live="polite">
          {status.paused
            ? t("scan.paused")
            : status.phase === "hashing"
              ? t("scan.hashing", {
                  done: formatCount(status.groupsDone ?? 0, locale),
                  total: formatCount(status.groupsTotal ?? 0, locale),
                })
              : t("scan.walking", {
                  files: formatCount(status.filesSeen ?? 0, locale),
                  size: formatBytes(status.bytesSeen ?? 0, locale),
                })}{" "}
          <span className="text-muted">{seconds(status.elapsedMs)}</span>
        </p>
      )}
      {error && (
        <p role="alert" className="border-l-2 border-text pl-4 text-sm">
          {t("storage.error", { reason: error })}
        </p>
      )}
      {report && (
        <div className="flex flex-col gap-5 border-t border-border pt-6">
          <div>
            <p className="text-lg font-medium">
              {formatBytes(report.bytes ?? 0, locale)}{" "}
              <span className="text-sm text-muted">
                · {t("storage.fileCount", { count: formatCount(report.files ?? 0, locale) })}
              </span>
            </p>
            {(report.cancelled || (report.unreadableDirs ?? 0) > 0) && (
              <p className="mt-1 text-xs text-muted">
                {report.cancelled ? `${t("scan.partial")} ` : ""}
                {(report.unreadableDirs ?? 0) > 0
                  ? t("search.unreadable", {
                      count: formatCount(report.unreadableDirs ?? 0, locale),
                    })
                  : ""}
              </p>
            )}
            <div className="mt-2 flex flex-wrap items-center gap-3">
              <p className="text-xs text-muted">
                {report.finishedMs != null
                  ? t("scan.doneAt", { date: whenDone(report.finishedMs, locale) })
                  : t("scan.doneEarlier")}
              </p>
              <Button variant="secondary" className="px-3 py-1 text-xs" onClick={rescan}>
                {t("scan.again")}
              </Button>
            </div>
          </div>
          <SegmentedControl
            label={t("scan.view")}
            options={(["summary", "files", "folders", "old", "duplicates"] as const).map((v) => ({
              value: v,
              label: t(`scan.views.${v}`),
            }))}
            value={view}
            onValueChange={(v) => {
              setKindFilter(null);
              setView(v);
            }}
          />
          {view === "summary" && (
            <div className="flex flex-col gap-6">
              <div>
                <h3 className="text-xs font-medium uppercase tracking-widest text-muted">
                  {t("scan.suggestions")}
                </h3>
                {suggestions.length === 0 ? (
                  <p className="mt-2 text-sm">{t("scan.noSuggestions")}</p>
                ) : (
                  <ul className="mt-2 divide-y divide-border">
                    {suggestions.map((s) => (
                      <li
                        key={s.id}
                        className="flex flex-wrap items-center justify-between gap-3 py-3"
                      >
                        <div className="min-w-0 flex-1">
                          <p className="text-sm font-medium">
                            {t(`scan.suggest.${s.id}.title`, {
                              size: formatBytes(s.bytes, locale),
                              count: s.count ?? 0,
                            })}
                          </p>
                          <p className="text-xs text-muted">
                            {t(`scan.suggest.${s.id}.why`)} · {t(`scan.risk.${s.risk}`)}
                          </p>
                        </div>
                        <Button
                          variant="secondary"
                          onClick={() => {
                            setKindFilter(s.kind ?? null);
                            setView(s.view);
                          }}
                        >
                          {t("scan.see")}
                        </Button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
              {report.mode !== "quick" && (
                <div>
                  <h3 className="text-xs font-medium uppercase tracking-widest text-muted">
                    {t("growth.sinceLast")}
                  </h3>
                  {report.growthSinceMs == null ? (
                    <p className="mt-2 text-sm text-muted">{t("growth.firstScan")}</p>
                  ) : (
                    <>
                      <p className="mt-1 text-xs text-muted">
                        {t("growth.sinceLastHint", {
                          date: formatDate(report.growthSinceMs, locale),
                        })}
                      </p>
                      {report.growth.length === 0 ? (
                        <p className="mt-2 text-sm">{t("growth.sinceLastNone")}</p>
                      ) : (
                        <ul className="mt-2 divide-y divide-border">
                          {report.growth.map((g) => (
                            <li
                              key={g.path}
                              className="flex items-baseline justify-between gap-3 py-2"
                            >
                              <span className="selectable min-w-0 truncate text-sm" title={g.path}>
                                {g.path}
                              </span>
                              <span className="shrink-0 text-sm tabular-nums text-muted">
                                {t("growth.grew", {
                                  size: formatBytes(
                                    (g.bytes ?? 0) - (g.previousBytes ?? 0),
                                    locale,
                                  ),
                                  before: formatBytes(g.previousBytes ?? 0, locale),
                                })}
                              </span>
                            </li>
                          ))}
                        </ul>
                      )}
                    </>
                  )}
                </div>
              )}
              {report.topFolders.length > 0 && (
                <div>
                  <h3 className="text-xs font-medium uppercase tracking-widest text-muted">
                    {t("scan.topFolders")}
                  </h3>
                  <p className="mt-1 text-xs text-muted">{t("scan.topFoldersHint")}</p>
                  <ul className="mt-2 flex flex-col gap-2">
                    {report.topFolders.slice(0, 12).map((f) => (
                      <li key={f.path}>
                        <div className="flex justify-between gap-3 text-sm">
                          <span className="selectable min-w-0 truncate" title={f.path}>
                            {f.path}
                          </span>
                          <span className="shrink-0 tabular-nums text-muted">
                            {formatBytes(f.bytes ?? 0, locale)} ·{" "}
                            {formatNumber(
                              (report.bytes ?? 0) > 0
                                ? ((f.bytes ?? 0) / (report.bytes ?? 1)) * 100
                                : 0,
                              locale,
                            )}{" "}
                            %
                          </span>
                        </div>
                        <div className="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-border">
                          <div
                            className="h-full bg-text"
                            style={{
                              width: `${Math.min(100, (report.bytes ?? 0) > 0 ? ((f.bytes ?? 0) / (report.bytes ?? 1)) * 100 : 0)}%`,
                            }}
                          />
                        </div>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              <div>
                <h3 className="text-xs font-medium uppercase tracking-widest text-muted">
                  {t("scan.byKind")}
                </h3>
                <ul className="mt-2 flex flex-col gap-2">
                  {report.byKind.map((k) => (
                    <li key={k.kind}>
                      <div className="flex justify-between gap-3 text-sm">
                        <span>{t(`search.kind.${k.kind}`)}</span>
                        <span className="tabular-nums text-muted">
                          {formatBytes(k.bytes ?? 0, locale)} ·{" "}
                          {t("storage.fileCount", { count: formatCount(k.files ?? 0, locale) })}
                        </span>
                      </div>
                      <div className="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-border">
                        <div
                          className="h-full bg-text"
                          style={{ width: `${((k.bytes ?? 0) / maxKind) * 100}%` }}
                        />
                      </div>
                    </li>
                  ))}
                </ul>
              </div>
            </div>
          )}
          {view === "files" && (
            <>
              {kindFilter && (
                <p className="mb-3 flex flex-wrap items-center gap-3 text-xs text-muted">
                  {t("scan.filtering", { kind: t(`search.kind.${kindFilter}`) })}
                  <Button
                    variant="ghost"
                    className="px-2 py-1 text-xs"
                    onClick={() => setKindFilter(null)}
                  >
                    {t("scan.clearFilter")}
                  </Button>
                </p>
              )}
              <FileHitList
                hits={
                  kindFilter
                    ? report.bigFiles.filter((f) => f.kind === kindFilter)
                    : report.bigFiles
                }
                onCleaned={applyRemoved}
              />
            </>
          )}
          {view === "old" &&
            (report.oldFiles.length === 0 ? (
              <p className="text-sm text-muted">{t("scan.oldNone")}</p>
            ) : (
              <>
                <p className="mb-3 text-xs text-muted">{t("scan.oldHint")}</p>
                <FileHitList hits={report.oldFiles} onCleaned={applyRemoved} />
              </>
            ))}
          {view === "folders" && (
            <ul className="divide-y divide-border">
              {report.bigFolders.map((f) => (
                <li key={f.path} className="flex items-baseline justify-between gap-3 py-2">
                  <span className="selectable min-w-0 truncate text-sm" title={f.path}>
                    {f.path}
                  </span>
                  <span className="shrink-0 text-sm tabular-nums text-muted">
                    {formatBytes(f.bytes ?? 0, locale)} ·{" "}
                    {t("storage.fileCount", { count: formatCount(f.files ?? 0, locale) })}
                  </span>
                </li>
              ))}
            </ul>
          )}
          {view === "duplicates" && <DuplicateSets report={report} onCleaned={applyRemoved} />}
        </div>
      )}
    </section>
  );
}

import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type SearchResultDto as Result, type VolumeDto_Serialize } from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { Select } from "../components/ui/Select";
import { TextField } from "../components/ui/TextField";
import { useFileCleanup } from "../lib/useFileCleanup";
import { formatBytes, formatNumber } from "../format";

const KINDS = [
  "image",
  "video",
  "audio",
  "document",
  "archive",
  "installer",
  "diskImage",
  "log",
  "other",
] as const;
const MB = 1024 * 1024;
const SIZES = [0, 10, 100, 500, 1024];
const AGES = ["", "30", "90", "180", "365", "730"];
const CUSTOM = "__custom";

export function formatDate(ms: number | null | undefined, locale: string): string {
  if (ms == null) return "—";
  return new Date(ms).toLocaleDateString(locale, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

/** Pesquisa de arquivos por nome, tipo, tamanho, idade e pasta. Apagar passa pela pré-visualização. */
export function SearchPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [volumes, setVolumes] = useState<VolumeDto_Serialize[]>([]);
  const [where, setWhere] = useState("");
  const [custom, setCustom] = useState("");
  const [name, setName] = useState("");
  const [kinds, setKinds] = useState<Set<string>>(new Set());
  const [minMb, setMinMb] = useState("100");
  const [age, setAge] = useState("");
  const [running, setRunning] = useState(false);
  const [seen, setSeen] = useState(0);
  const [result, setResult] = useState<Result | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const cleanup = useFileCleanup(() => {
    setSelected(new Set());
    void run();
  });

  useEffect(() => {
    void commands.listVolumes().then((r) => {
      if (r.status === "ok") {
        setVolumes(r.data);
        setWhere((w) => w || (r.data[0]?.mount ?? CUSTOM));
      }
    });
  }, []);

  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => {
      void commands.fileSearchStatus().then((r) => {
        if (r.status === "ok") setSeen(r.data.filesSeen ?? 0);
      });
    }, 500);
    return () => window.clearInterval(timer);
  }, [running]);

  const root = where === CUSTOM ? custom.trim() : where;

  async function run() {
    if (!root) return;
    setError(null);
    setRunning(true);
    setSelected(new Set());
    const started = await commands.startFileSearch({
      roots: [root],
      name: name.trim() || null,
      kinds: [...kinds],
      minSizeBytes: Number(minMb) * MB,
      olderThanDays: age ? Number(age) : null,
    });
    if (started.status === "error") setError(started.error);
    const s = await commands.fileSearchStatus();
    if (s.status === "ok") setResult(s.data.result ?? null);
    setRunning(false);
  }

  const options = [
    ...volumes.map((v) => ({ value: v.mount, label: v.mount })),
    { value: CUSTOM, label: t("search.folder") },
  ];
  const deletable = useMemo(
    () => (result?.hits ?? []).filter((h) => h.blocked === null).map((h) => h.path),
    [result],
  );
  const total = (result?.hits ?? [])
    .filter((h) => selected.has(h.path))
    .reduce((n, h) => n + (h.sizeBytes ?? 0), 0);

  return (
    <section aria-labelledby="pesquisa" className="flex flex-col gap-6">
      <div>
        <h2 id="pesquisa" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("search.title")}
        </h2>
        <p className="mt-2 text-xs text-muted">{t("search.intro")}</p>
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <Select
          label={t("search.where")}
          options={options}
          value={where}
          onValueChange={setWhere}
        />
        {where === CUSTOM && (
          <TextField
            label={t("search.folderPath")}
            value={custom}
            placeholder="D:\Jogos"
            onChange={(e) => setCustom(e.target.value)}
          />
        )}
        <TextField
          label={t("search.name")}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <Select
          label={t("search.minSize")}
          options={SIZES.map((s) => ({
            value: String(s),
            label: s === 0 ? t("search.anySize") : formatBytes(s * MB, locale),
          }))}
          value={minMb}
          onValueChange={setMinMb}
        />
        <Select
          label={t("search.age")}
          options={AGES.map((a) => ({
            value: a,
            label: a === "" ? t("search.anyAge") : t("search.olderThan", { days: a }),
          }))}
          value={age}
          onValueChange={setAge}
        />
      </div>
      <fieldset>
        <legend className="text-sm text-muted">{t("search.kinds")}</legend>
        <div className="mt-2 flex flex-wrap gap-x-6 gap-y-2">
          {KINDS.map((k) => (
            <Checkbox
              key={k}
              label={t(`search.kind.${k}`)}
              checked={kinds.has(k)}
              onCheckedChange={(v) =>
                setKinds((prev) => {
                  const next = new Set(prev);
                  if (v) next.add(k);
                  else next.delete(k);
                  return next;
                })
              }
            />
          ))}
        </div>
      </fieldset>
      <div className="flex flex-wrap items-center gap-3">
        <Button disabled={running || !root} onClick={() => void run()}>
          {running ? t("search.running") : t("search.run")}
        </Button>
        {running && (
          <>
            <Button variant="secondary" onClick={() => void commands.cancelFileSearch()}>
              {t("storage.cancel")}
            </Button>
            <span className="text-xs text-muted" aria-live="polite">
              {t("search.seen", { count: formatNumber(seen, locale) })}
            </span>
          </>
        )}
      </div>
      {error && (
        <p role="alert" className="border-l-2 border-text pl-4 text-sm">
          {t("storage.error", { reason: error })}
        </p>
      )}
      {result && !running && (
        <div>
          <p className="text-sm" aria-live="polite">
            {result.hits.length === 0
              ? t("search.none")
              : t("search.found", { count: formatNumber(result.matched ?? 0, locale) })}
            {result.truncated ? ` ${t("search.truncated", { max: result.hits.length })}` : ""}
            {result.cancelled ? ` ${t("storage.cancelled")}` : ""}
          </p>
          {(result.unreadableDirs ?? 0) > 0 && (
            <p className="mt-1 text-xs text-muted">
              {t("search.unreadable", { count: formatNumber(result.unreadableDirs ?? 0, locale) })}
            </p>
          )}
          {result.hits.length > 0 && (
            <>
              <div className="mt-3 flex flex-wrap items-center gap-3">
                <Button
                  variant="secondary"
                  onClick={() => setSelected(new Set(deletable))}
                  disabled={deletable.length === 0}
                >
                  {t("search.selectAll")}
                </Button>
                <Button
                  variant="secondary"
                  onClick={() => setSelected(new Set())}
                  disabled={selected.size === 0}
                >
                  {t("search.clear")}
                </Button>
                <Button
                  disabled={selected.size === 0}
                  onClick={() => void cleanup.ask([...selected])}
                >
                  {t("search.review", { count: selected.size, size: formatBytes(total, locale) })}
                </Button>
              </div>
              <ul className="mt-4 divide-y divide-border">
                {result.hits.map((h) => (
                  <li key={h.path} className="flex items-start gap-3 py-2">
                    <Checkbox
                      label={h.path}
                      hideLabel
                      checked={selected.has(h.path)}
                      disabled={h.blocked !== null}
                      onCheckedChange={(v) =>
                        setSelected((prev) => {
                          const next = new Set(prev);
                          if (v) next.add(h.path);
                          else next.delete(h.path);
                          return next;
                        })
                      }
                    />
                    <div className="min-w-0 flex-1">
                      <p className="selectable truncate text-sm" title={h.path}>
                        {h.path}
                      </p>
                      <p className="text-xs text-muted">
                        {t(`search.kind.${h.kind}`)} · {formatDate(h.modifiedMs, locale)}
                        {h.blocked ? ` · ${t(`search.blocked.${h.blocked}`)}` : ""}
                      </p>
                    </div>
                    <span className="shrink-0 text-sm tabular-nums">
                      {formatBytes(h.sizeBytes ?? 0, locale)}
                    </span>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
      {cleanup.dialog}
    </section>
  );
}

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type SearchResultDto as Result, type VolumeDto_Serialize } from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { Select } from "../components/ui/Select";
import { TextField } from "../components/ui/TextField";
import { FileHitList } from "./FileHitList";
import { formatBytes, formatCount } from "../format";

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

/** Campos e resultado da pesquisa, guardados para sobreviver a sair e voltar à tela (até fechar o Klyn). */
const remembered: {
  where: string;
  custom: string;
  name: string;
  kinds: Set<string>;
  minMb: string;
  age: string;
  result: Result | null;
} = { where: "", custom: "", name: "", kinds: new Set(), minMb: "100", age: "", result: null };

/** Pesquisa de arquivos por nome, tipo, tamanho, idade e pasta. Apagar passa pela pré-visualização. */
export function SearchPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [volumes, setVolumes] = useState<VolumeDto_Serialize[]>([]);
  const [where, setWhere] = useState(remembered.where);
  const [custom, setCustom] = useState(remembered.custom);
  const [name, setName] = useState(remembered.name);
  const [kinds, setKinds] = useState<Set<string>>(remembered.kinds);
  const [minMb, setMinMb] = useState(remembered.minMb);
  const [age, setAge] = useState(remembered.age);
  const [running, setRunning] = useState(false);
  const [seen, setSeen] = useState(0);
  const [result, setResult] = useState<Result | null>(remembered.result);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    Object.assign(remembered, { where, custom, name, kinds, minMb, age, result });
  }, [where, custom, name, kinds, minMb, age, result]);

  useEffect(() => {
    if (remembered.result === null)
      void commands.fileSearchStatus().then((r) => {
        if (r.status === "ok" && r.data.result) setResult((cur) => cur ?? r.data.result ?? null);
      });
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

  type Query = { name: string; kinds: string[]; minMb: string; age: string };

  /** Atalhos de 1 clique: preenchem os campos e já pesquisam no local escolhido. */
  const PRESETS: { id: string; query: Query }[] = [
    { id: "big", query: { name: "", kinds: [], minMb: "1024", age: "" } },
    { id: "stale", query: { name: "", kinds: [], minMb: "10", age: "180" } },
    {
      id: "installers",
      query: { name: "", kinds: ["installer", "diskImage"], minMb: "0", age: "" },
    },
    { id: "videos", query: { name: "", kinds: ["video"], minMb: "100", age: "" } },
  ];

  function applyPreset(q: Query) {
    setName(q.name);
    setKinds(new Set(q.kinds));
    setMinMb(q.minMb);
    setAge(q.age);
    void run(q);
  }

  async function run(q?: Query) {
    if (!root) return;
    const query = q ?? { name, kinds: [...kinds], minMb, age };
    setError(null);
    setRunning(true);
    const started = await commands.startFileSearch({
      roots: [root],
      name: query.name.trim() || null,
      kinds: query.kinds,
      minSizeBytes: Number(query.minMb) * MB,
      olderThanDays: query.age ? Number(query.age) : null,
    });
    if (started.status === "error") setError(started.error);
    const s = await commands.fileSearchStatus();
    if (s.status === "ok") setResult(s.data.result ?? null);
    setRunning(false);
  }

  /** Tira da lista o que foi limpo ou movido, sem pesquisar de novo. */
  function removeFound(removed: string[]) {
    const gone = new Set(removed);
    setResult((r) =>
      r
        ? {
            ...r,
            hits: r.hits.filter((h) => !gone.has(h.path)),
            matched: Math.max(0, (r.matched ?? 0) - r.hits.filter((h) => gone.has(h.path)).length),
          }
        : r,
    );
  }

  const options = [
    ...volumes.map((v) => ({ value: v.mount, label: v.mount })),
    { value: CUSTOM, label: t("search.folder") },
  ];
  return (
    <section aria-labelledby="pesquisa" className="flex flex-col gap-6">
      <div>
        <h2 id="pesquisa" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("search.title")}
        </h2>
        <p className="mt-2 text-xs text-muted">{t("search.intro")}</p>
      </div>
      <div
        className="flex flex-wrap items-center gap-2"
        role="group"
        aria-label={t("search.presets")}
      >
        <span className="text-xs text-muted">{t("search.presets")}</span>
        {PRESETS.map((p) => (
          <Button
            key={p.id}
            variant="secondary"
            className="px-3 py-1 text-xs"
            disabled={running || !root}
            onClick={() => applyPreset(p.query)}
          >
            {t(`search.preset.${p.id}`)}
          </Button>
        ))}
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
              {t("search.seen", { count: formatCount(seen, locale) })}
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
              : t("search.found", { count: formatCount(result.matched ?? 0, locale) })}
            {result.truncated ? ` ${t("search.truncated", { max: result.hits.length })}` : ""}
            {result.cancelled ? ` ${t("storage.cancelled")}` : ""}
          </p>
          {(result.unreadableDirs ?? 0) > 0 && (
            <p className="mt-1 text-xs text-muted">
              {t("search.unreadable", { count: formatCount(result.unreadableDirs ?? 0, locale) })}
            </p>
          )}
          {result.hits.length > 0 && (
            <div className="mt-3">
              <FileHitList hits={result.hits} onCleaned={removeFound} sortable />
            </div>
          )}
        </div>
      )}
    </section>
  );
}

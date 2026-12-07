import { DiskHealthPanel } from "./DiskHealthPanel";
import { SearchPanel } from "./SearchPanel";
import { ScanPanel } from "./ScanPanel";
import { DiskGrowthPanel } from "./DiskGrowthPanel";
import { AutoCleanPanel } from "./AutoCleanPanel";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type CleanupCandidateDto as Candidate,
  type CleanupCategoryDto_Serialize as Category,
  type StorageStatusDto_Serialize as Status,
  type UsageNodeDto,
  type VolumeDto_Serialize as Volume,
} from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { PlanPreview } from "../components/ui/PlanPreview";
import { useToast } from "../components/ui/Toast";
import { QuarantineList } from "./QuarantineList";
import { ResiduesPanel } from "./ResiduesPanel";
import { formatBytes, formatNumber, formatCount } from "../format";
import { PageTitle } from "../components/ui/Page";

/** Nó com números sempre presentes (a ponte marca como anuláveis os tipos recursivos). */
type ReviewRow = { path: string; allowed: boolean; reason: string | null };

type Node = {
  name: string;
  isDir: boolean;
  sizeBytes: number;
  files: number;
  children: Node[];
  othersBytes: number;
  partial: boolean;
};

function toNode(n: UsageNodeDto): Node {
  return {
    name: n.name,
    isDir: n.isDir,
    sizeBytes: n.sizeBytes ?? 0,
    files: n.files ?? 0,
    children: n.children.map(toNode),
    othersBytes: n.othersBytes ?? 0,
    partial: n.partial,
  };
}

/** Junta o caminho da raiz com os nomes percorridos na árvore. */
function joinPath(root: string, names: string[]): string {
  const sep = root.includes("/") && !root.includes("\\") ? "/" : "\\";
  return [root.replace(/[\\/]+$/, ""), ...names].join(sep);
}

/** Maiores arquivos entre os nós guardados na árvore (a árvore guarda os maiores de cada pasta). */
export function largestFiles(node: Node, trail: string[] = [], out: Entry[] = []): Entry[] {
  for (const c of node.children) {
    if (c.isDir) largestFiles(c, [...trail, c.name], out);
    else out.push({ path: [...trail, c.name], size: c.sizeBytes });
  }
  return out;
}
type Entry = { path: string[]; size: number };

export function StoragePage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [volumes, setVolumes] = useState<Volume[] | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [trail, setTrail] = useState<string[]>([]);
  const [categories, setCategories] = useState<Category[] | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [items, setItems] = useState<Candidate[] | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [review, setReview] = useState<{
    category: string;
    paths: string[];
    rows: ReviewRow[];
  } | null>(null);
  const [refreshKey, setRefreshKey] = useState(0);
  const [destination, setDestination] = useState("quarantine");
  const permanent = destination === "permanent";
  const toast = useToast();
  const [tab, setTab] = useState<"overview" | "scan" | "search" | "clean">("overview");

  useEffect(() => {
    void commands.listVolumes().then((r) => {
      if (r.status === "ok") setVolumes(r.data);
      else setError(r.error);
    });
    void commands.storageStatus().then((r) => {
      if (r.status === "ok") setStatus(r.data);
    });
    void commands.cleanupOverview().then((r) => {
      if (r.status === "ok") setCategories(r.data);
    });
  }, []);

  useEffect(() => {
    void commands.getCleanupDestination().then((r) => {
      if (r.status === "ok") setDestination(r.data);
    });
  }, []);

  const running = status?.running ?? false;
  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => {
      void commands.storageStatus().then((r) => {
        if (r.status === "ok") setStatus(r.data);
      });
    }, 500);
    return () => window.clearInterval(timer);
  }, [running]);

  const toggle = useCallback(
    async (id: string) => {
      if (open === id) {
        setOpen(null);
        return;
      }
      setOpen(id);
      setItems(null);
      setSelected(new Set());
      setReview(null);
      const r = await commands.cleanupCandidates(id);
      if (r.status === "ok") setItems(r.data);
      else setError(r.error);
    },
    [open],
  );

  const reload = useCallback(async (id: string) => {
    const [cats, list] = await Promise.all([
      commands.cleanupOverview(),
      commands.cleanupCandidates(id),
    ]);
    if (cats.status === "ok") setCategories(cats.data);
    if (list.status === "ok") setItems(list.data);
  }, []);

  const startReview = async (category: string) => {
    const paths = [...selected];
    const r = await commands.cleanupReview(category, paths);
    if (r.status === "ok") setReview({ category, paths, rows: r.data });
    else setError(r.error);
  };

  const confirmClean = async () => {
    if (!review) return;
    const { category, paths } = review;
    setReview(null);
    const elevated = categories?.find((c) => c.id === category)?.needsElevation ?? false;
    const r = elevated
      ? await commands.cleanupRunElevated(category, paths)
      : await commands.cleanupRun(category, paths);
    if (r.status === "error") {
      toast("failure", t("storage.cleanup.runFailed", { reason: r.error }));
      return;
    }
    const ok = r.data.items.filter(
      (i) => i.status === "quarantined" || i.status === "deleted" || i.status === "recycled",
    ).length;
    const bad = r.data.items.length - ok;
    toast(
      bad === 0 ? "success" : ok === 0 ? "failure" : "partial",
      t(`storage.cleanup.result.${destination}`, { ok, bad }) +
        (r.data.journaled ? "" : ` ${t("storage.cleanup.notJournaled")}`),
    );
    setSelected(new Set());
    setRefreshKey((k) => k + 1);
    await reload(category);
  };

  const start = useCallback(async (root: string) => {
    setError(null);
    setTrail([]);
    setStatus({ running: true, root, filesSeen: 0, bytesSeen: 0, report: null });
    const result = await commands.startStorageScan(root);
    if (result.status === "error") setError(result.error);
    const s = await commands.storageStatus();
    if (s.status === "ok") setStatus(s.data);
  }, []);

  const report = status?.report ?? null;
  const root = useMemo(() => (report ? toNode(report.root) : null), [report]);
  let node: Node | null = root;
  for (const name of trail) node = node?.children.find((c) => c.name === name && c.isDir) ?? node;
  const files = node
    ? largestFiles(node)
        .sort((a, b) => b.size - a.size)
        .slice(0, 10)
    : [];

  return (
    <section className="flex flex-col gap-10">
      <PageTitle title={t("modules.storage.name")} lead={t("storage.intro")} />

      <SegmentedControl
        label={t("storage.tabs.label")}
        options={[
          { value: "overview", label: t("storage.tabs.overview") },
          { value: "scan", label: t("storage.tabs.scan") },
          { value: "search", label: t("storage.tabs.search") },
          { value: "clean", label: t("storage.tabs.clean") },
        ]}
        value={tab}
        onValueChange={setTab}
      />

      {error && (
        <p role="alert" className="border-l-2 border-text pl-4 text-sm">
          {t("storage.error", { reason: error })}
        </p>
      )}

      {tab === "overview" && (
        <section aria-labelledby="volumes" className="border-t border-border pt-6">
          <h2 id="volumes" className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("storage.volumes")}
          </h2>
          {volumes === null ? (
            <p className="mt-3 text-sm text-muted">{t("cpu.waiting")}</p>
          ) : (
            <ul className="mt-3 flex flex-wrap gap-3">
              {volumes.map((v) => (
                <li key={v.mount}>
                  <Button
                    variant="secondary"
                    disabled={running}
                    onClick={() => void start(v.mount)}
                  >
                    {v.mount} · {formatBytes((v.totalBytes ?? 0) - (v.freeBytes ?? 0), locale)}{" "}
                    {t("storage.used")}
                  </Button>
                </li>
              ))}
            </ul>
          )}
          <p className="mt-3 text-xs text-muted">{t("storage.readOnly")}</p>
        </section>
      )}

      {tab === "overview" && <DiskGrowthPanel />}

      {tab === "overview" && <DiskHealthPanel />}

      {tab === "scan" && <ScanPanel />}

      {tab === "search" && <SearchPanel />}

      {tab === "clean" && (
        <section aria-labelledby="limpeza" className="border-t border-border pt-6">
          <h2 id="limpeza" className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("storage.cleanup.title")}
          </h2>
          <p className="mt-2 text-xs text-muted">{t("storage.cleanup.intro")}</p>
          {categories === null ? (
            <p className="mt-3 text-sm text-muted">{t("cpu.waiting")}</p>
          ) : (
            <ul className="mt-3 flex flex-col gap-3">
              {categories.map((c) => (
                <li key={c.id}>
                  <div className="flex items-baseline justify-between gap-3 text-sm">
                    <span>{t(`storage.cleanup.cat.${c.id}.name`)}</span>
                    <span className="shrink-0 tabular-nums text-muted">
                      {c.path === null
                        ? t("cpu.unavailable")
                        : `${formatBytes(c.bytes ?? 0, locale)} · ${t("storage.fileCount", { count: formatCount(c.files ?? 0, locale) })}`}
                    </span>
                  </div>
                  <p className="text-xs text-muted">{t(`storage.cleanup.cat.${c.id}.what`)}</p>
                  {c.path !== null && (
                    <Button
                      variant="ghost"
                      className="mt-1 px-2 py-1 text-xs"
                      aria-expanded={open === c.id}
                      onClick={() => void toggle(c.id)}
                    >
                      {open === c.id
                        ? t("storage.cleanup.hideItems")
                        : t("storage.cleanup.showItems")}
                    </Button>
                  )}
                  {open === c.id && (
                    <div className="mt-1 border-l border-border pl-4">
                      {items === null ? (
                        <p className="text-xs text-muted">{t("cpu.waiting")}</p>
                      ) : items.length === 0 ? (
                        <p className="text-xs text-muted">{t("storage.cleanup.noItems")}</p>
                      ) : (
                        <>
                          <ul className="flex flex-col gap-2">
                            {items.map((i) => (
                              <li key={i.path} className="flex items-center justify-between gap-3">
                                <Checkbox
                                  label={`${i.name}${i.isDir ? " \\" : ""} · ${formatBytes(i.bytes ?? 0, locale)}`}
                                  checked={selected.has(i.path)}
                                  onCheckedChange={(v) =>
                                    setSelected((prev) => {
                                      const next = new Set(prev);
                                      if (v) next.add(i.path);
                                      else next.delete(i.path);
                                      return next;
                                    })
                                  }
                                  disabled={c.needsElevation && !permanent}
                                />
                              </li>
                            ))}
                          </ul>
                          {c.needsElevation && !permanent ? (
                            <p className="mt-2 text-xs text-muted">
                              {t("storage.cleanup.needsPermanent")}
                            </p>
                          ) : (
                            <Button
                              className="mt-3"
                              disabled={selected.size === 0}
                              onClick={() => void startReview(c.id)}
                            >
                              {t("storage.cleanup.review", { count: selected.size })}
                            </Button>
                          )}
                        </>
                      )}
                    </div>
                  )}
                  {(c.needsElevation || c.partial) && (
                    <p className="text-xs text-muted">
                      {c.needsElevation ? t("storage.cleanup.elevation") : ""}{" "}
                      {c.partial ? t("storage.cleanup.partial") : ""}
                    </p>
                  )}
                </li>
              ))}
            </ul>
          )}
        </section>
      )}

      {tab === "clean" && review && (
        <PlanPreview
          title={t(`storage.cleanup.planTitle.${destination}`)}
          items={review.rows.map((r) => ({
            id: r.path,
            label: r.path,
            detail: r.allowed
              ? t(`storage.cleanup.allowed.${destination}`)
              : t("storage.cleanup.blocked"),
          }))}
          confirmLabel={t(
            permanent ? "storage.cleanup.confirmPermanent" : "storage.cleanup.confirm",
          )}
          cancelLabel={t("storage.cleanup.cancel")}
          emptyText={t("storage.cleanup.noItems")}
          onConfirm={() => void confirmClean()}
          onCancel={() => setReview(null)}
        />
      )}

      {tab === "clean" && <AutoCleanPanel onChanged={() => setRefreshKey((k) => k + 1)} />}

      {tab === "clean" && <ResiduesPanel />}

      {tab === "clean" && (
        <QuarantineList refreshKey={refreshKey} onChanged={() => setRefreshKey((k) => k + 1)} />
      )}

      {tab === "overview" && running && status && (
        <section className="border-t border-border pt-6" aria-live="polite">
          <p className="text-sm">
            {t("storage.scanning", {
              root: status.root ?? "",
              files: formatCount(status.filesSeen ?? 0, locale),
              size: formatBytes(status.bytesSeen ?? 0, locale),
            })}
          </p>
          <Button
            className="mt-3"
            variant="secondary"
            onClick={() => void commands.cancelStorageScan()}
          >
            {t("storage.cancel")}
          </Button>
        </section>
      )}

      {tab === "overview" && report && node && !running && (
        <section aria-labelledby="mapa" className="border-t border-border pt-6">
          <h2 id="mapa" className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("storage.map")}
          </h2>
          {(report.cancelled || root?.partial) && (
            <p className="mt-2 text-sm">
              {t("storage.partial", {
                links: formatCount(report.skippedLinks ?? 0, locale),
                unreadable: formatCount(report.unreadableDirs ?? 0, locale),
              })}
              {report.cancelled ? ` ${t("storage.cancelled")}` : ""}
            </p>
          )}
          <p className="mt-3 flex flex-wrap items-center gap-1 text-sm">
            <button className="underline" onClick={() => setTrail([])}>
              {root?.name}
            </button>
            {trail.map((name, i) => (
              <span key={`${name}-${i}`}>
                {" / "}
                <button className="underline" onClick={() => setTrail(trail.slice(0, i + 1))}>
                  {name}
                </button>
              </span>
            ))}
          </p>
          <p className="mt-1 text-lg font-medium">
            {formatBytes(node.sizeBytes, locale)}{" "}
            <span className="text-sm text-muted">
              · {t("storage.fileCount", { count: formatCount(node.files, locale) })}
            </span>
          </p>
          <ul className="mt-3 flex flex-col gap-2">
            {node.children.slice(0, 20).map((c) => {
              const pct = node && node.sizeBytes > 0 ? (c.sizeBytes / node.sizeBytes) * 100 : 0;
              return (
                <li key={c.name}>
                  <div className="flex items-baseline justify-between gap-3 text-sm">
                    {c.isDir && c.children.length + c.othersBytes > 0 ? (
                      <button
                        className="truncate text-left underline"
                        onClick={() => setTrail([...trail, c.name])}
                      >
                        {c.name}
                      </button>
                    ) : (
                      <span className="truncate">{c.name}</span>
                    )}
                    <span className="shrink-0 tabular-nums text-muted">
                      {formatBytes(c.sizeBytes, locale)} · {formatNumber(pct, locale)} %
                    </span>
                  </div>
                  <div className="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-border">
                    <div className="h-full bg-text" style={{ width: `${Math.min(100, pct)}%` }} />
                  </div>
                </li>
              );
            })}
          </ul>
          {node.othersBytes > 0 && (
            <p className="mt-2 text-xs text-muted">
              {t("storage.others", { size: formatBytes(node.othersBytes, locale) })}
            </p>
          )}

          <h3 className="mt-6 text-xs font-medium uppercase tracking-widest text-muted">
            {t("storage.largestFiles")}
          </h3>
          {files.length === 0 ? (
            <p className="mt-2 text-sm text-muted">{t("storage.noFiles")}</p>
          ) : (
            <ul className="mt-2 flex flex-col gap-1 text-sm">
              {files.map((f) => (
                <li key={f.path.join("/")} className="flex justify-between gap-3">
                  <span
                    className="truncate"
                    title={joinPath(status?.root ?? "", [...trail, ...f.path])}
                  >
                    {f.path.join(" / ")}
                  </span>
                  <span className="shrink-0 tabular-nums text-muted">
                    {formatBytes(f.size, locale)}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </section>
  );
}

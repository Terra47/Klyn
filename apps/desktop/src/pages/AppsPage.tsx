import { Fragment, useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type InstalledAppDto as App,
  type UninstallReviewDto,
  type ResidueDto,
} from "../bindings";
import { Button } from "../components/ui/Button";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { useToast } from "../components/ui/Toast";
import { SearchField } from "../components/ui/SearchField";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Select } from "../components/ui/Select";
import { formatBytes, formatCount } from "../format";
import { PageTitle } from "../components/ui/Page";
import { appTag } from "../lib/appTags";
import { AGES, familyTitle, groupFamilies, olderThan, type AgeKey } from "../lib/appFamilies";
import { Checkbox } from "../components/ui/Checkbox";

export function AppsPage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [apps, setApps] = useState<App[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<"all" | "win32" | "msix">("all");
  const [sort, setSort] = useState("size");
  const [grouped, setGrouped] = useState(false);
  const [age, setAge] = useState<AgeKey>("any");
  const [openFamilies, setOpenFamilies] = useState<Set<string>>(new Set());
  const toast = useToast();
  const [pending, setPending] = useState<UninstallReviewDto | null>(null);
  const [target, setTarget] = useState<App | null>(null);
  const [leftovers, setLeftovers] = useState<{ name: string; rows: ResidueDto[] } | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    const r = await commands.listInstalledApps();
    if (r.status === "ok") setApps(r.data);
    else setError(r.error);
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (leftovers) document.getElementById("sobras-secao")?.scrollIntoView({ block: "nearest" });
  }, [leftovers]);

  async function openFolder(path: string) {
    // A rota abre a pasta que contém o item; o "\x" faz o próprio caminho ser essa pasta.
    const r = await commands.openItemFolder(`${path.replace(/[\\/]+$/, "")}\\x`);
    if (r.status === "error") toast("failure", r.error);
  }

  async function copyPath(path: string) {
    try {
      await navigator.clipboard.writeText(path);
      toast("success", t("apps.pathCopied"));
    } catch {
      toast("failure", t("apps.copyFailed"));
    }
  }

  function reasonText(code: string | null | undefined): string {
    return code ? t(`apps.reasons.${code}`, { defaultValue: code }) : "";
  }

  // 1) Pergunta à política; 2) mostra a confirmação reforçada ou a recusa.
  async function askToUninstall(a: App) {
    const r = await commands.reviewUninstallApp(a.id);
    if (r.status === "error") {
      toast("failure", t("apps.uninstallFailed", { reason: r.error }));
      return;
    }
    if (r.data.verdict === "deny") {
      toast("failure", t("apps.refused", { name: r.data.name, reason: reasonText(r.data.reason) }));
      return;
    }
    setPending(r.data);
    setTarget(a);
    setDialogOpen(true);
  }

  async function confirmUninstall() {
    if (!pending) return;
    setBusy(true);
    const r = await commands.uninstallApp(pending.appId, pending.verdict === "confirm");
    setBusy(false);
    if (r.status === "error") {
      toast("failure", t("apps.uninstallFailed", { reason: r.error }));
      return;
    }
    const o = r.data;
    if (o.status === "succeeded") {
      toast("success", t("apps.uninstalled", { name: pending.name }));
      // Sugestão (só leitura) do que pode ter sobrado; nada é apagado.
      const found = await commands.appResidues(pending.name, target?.installLocation ?? null);
      if (found.status === "ok") setLeftovers({ name: pending.name, rows: found.data });
      else setLeftovers(null);
    } else if (o.status === "skipped")
      toast("partial", t("apps.alreadyGone", { name: pending.name }));
    else
      toast(
        "failure",
        t("apps.notUninstalled", {
          name: pending.name,
          reason:
            o.detail ??
            (o.failure ? t(`apps.failures.${o.failure}`, { defaultValue: o.failure }) : ""),
        }),
      );
    if (!o.journaled) toast("partial", t("apps.notJournaled"));
    void load();
  }

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = (apps ?? []).filter(
      (a) =>
        (kind === "all" || a.kind === kind) &&
        olderThan(a.installedMs, age, Date.now()) &&
        (!q || `${a.name} ${a.publisher ?? ""}`.toLowerCase().includes(q)),
    );
    const size = (a: App) => a.estimatedSizeBytes ?? -1;
    return list.sort((x, y) =>
      sort === "size" ? size(y) - size(x) : x.name.localeCompare(y.name, locale),
    );
  }, [apps, query, kind, sort, age, locale]);
  const rows = useMemo(
    () => (grouped ? groupFamilies(shown) : shown.map((a) => ({ kind: "app" as const, app: a }))),
    [grouped, shown],
  );
  const totalBytes = (apps ?? []).reduce((n, a) => n + (a.estimatedSizeBytes ?? 0), 0);

  const appRow = (a: App) => (
    <li
      key={a.id}
      className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-6 py-4 min-[900px]:grid-cols-[minmax(0,1fr)_7rem_auto]"
    >
      <div className="min-w-0">
        <p className="truncate text-[0.95rem]" title={a.name}>
          {a.name}
        </p>
        <p className="truncate text-xs text-muted">
          {[a.publisher, a.version, t(`apps.kind.${a.kind}`)].filter(Boolean).join(" · ")}
          {appTag(a) && (
            <span
              className="ml-2 rounded border border-border px-1.5 py-0.5 text-text"
              title={t(`apps.tagNote.${appTag(a)}`)}
            >
              {t(`apps.tag.${appTag(a)}`)}
            </span>
          )}
        </p>
        {a.installLocation && (
          <p className="selectable truncate text-xs text-muted/70" title={a.installLocation}>
            {a.installLocation}
          </p>
        )}
        {a.installLocation && (
          <div className="mt-1 flex gap-3">
            <button
              className="text-xs text-muted underline hover:text-text"
              onClick={() => void openFolder(a.installLocation ?? "")}
            >
              {t("apps.openFolder")}
            </button>
            <button
              className="text-xs text-muted underline hover:text-text"
              onClick={() => void copyPath(a.installLocation ?? "")}
            >
              {t("apps.copyPath")}
            </button>
          </div>
        )}
      </div>
      <p className="hidden text-right text-xs tabular-nums text-muted min-[900px]:block">
        {a.estimatedSizeBytes == null ? (
          <span title={t("apps.noSizeNote")}>{t("apps.noSize")}</span>
        ) : (
          formatBytes(a.estimatedSizeBytes, locale)
        )}
      </p>
      <Button
        variant="secondary"
        disabled={busy}
        aria-label={t("apps.uninstallAria", { name: a.name })}
        onClick={() => void askToUninstall(a)}
      >
        {t("apps.uninstall")}
      </Button>
    </li>
  );

  return (
    <section className="flex flex-col gap-10">
      <PageTitle title={t("modules.apps.name")} lead={t("apps.intro")} />

      {error && (
        <p role="alert" className="border-l-2 border-text pl-4 text-sm">
          {t("apps.error", { reason: error })}
        </p>
      )}

      <section aria-labelledby="lista" className="border-t border-border pt-6">
        <h2 id="lista" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("apps.list")}
        </h2>
        {apps === null ? (
          <p className="mt-3 text-sm text-muted">{error ? "" : t("cpu.waiting")}</p>
        ) : apps.length === 0 ? (
          <p className="mt-3 text-sm text-muted">{t("apps.empty")}</p>
        ) : (
          <>
            <p className="mt-3 text-lg font-medium tabular-nums">
              {t("apps.summary", {
                count: formatCount(apps.length, locale),
                size: formatBytes(totalBytes, locale),
              })}
            </p>
            <div className="mt-4 flex flex-wrap items-end gap-4">
              <SegmentedControl
                label={t("apps.filter")}
                options={(["all", "win32", "msix"] as const).map((k) => ({
                  value: k,
                  label: t(`apps.filters.${k}`),
                }))}
                value={kind}
                onValueChange={setKind}
              />
              <SearchField
                label={t("apps.search")}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                className="w-64"
              />
              <Select
                label={t("apps.sort")}
                hideLabel
                options={[
                  { value: "name", label: t("apps.sortName") },
                  { value: "size", label: t("apps.sortSize") },
                ]}
                value={sort}
                onValueChange={setSort}
              />
              <Select
                label={t("apps.age")}
                hideLabel
                options={(Object.keys(AGES) as AgeKey[]).map((k) => ({
                  value: k,
                  label: k === "any" ? t("apps.ageAny") : t("apps.ageOlder", { days: Number(k) }),
                }))}
                value={age}
                onValueChange={(v) => setAge(v as AgeKey)}
              />
              <Checkbox label={t("apps.group")} checked={grouped} onCheckedChange={setGrouped} />
            </div>
            {age !== "any" && <p className="mt-2 text-xs text-muted">{t("apps.ageNote")}</p>}
            {shown.length === 0 ? (
              <p className="mt-6 text-sm text-muted">{t("apps.noMatch")}</p>
            ) : (
              <ul className="mt-4 divide-y divide-border border-y border-border">
                {rows.map((r) =>
                  r.kind === "app" ? (
                    appRow(r.app)
                  ) : (
                    <Fragment key={`f:${r.key}`}>
                      <li className="py-3">
                        <button
                          className="flex w-full items-baseline justify-between gap-3 text-left"
                          aria-expanded={openFamilies.has(r.key)}
                          onClick={() =>
                            setOpenFamilies((prev) => {
                              const next = new Set(prev);
                              if (next.has(r.key)) next.delete(r.key);
                              else next.add(r.key);
                              return next;
                            })
                          }
                        >
                          <span>
                            {openFamilies.has(r.key) ? "▾" : "▸"} {familyTitle(r.apps)}
                            <span className="ml-2 text-xs text-muted">
                              {t("apps.familyCount", {
                                count: r.apps.length,
                                publisher: r.apps[0]?.publisher ?? "",
                              })}
                            </span>
                          </span>
                          <span className="text-xs tabular-nums text-muted">
                            {formatBytes(
                              r.apps.reduce((n, a) => n + (a.estimatedSizeBytes ?? 0), 0),
                              locale,
                            )}
                          </span>
                        </button>
                      </li>
                      {openFamilies.has(r.key) && r.apps.map((a) => appRow(a))}
                    </Fragment>
                  ),
                )}
              </ul>
            )}
          </>
        )}
        <p className="mt-3 max-w-2xl text-xs text-muted">{t("apps.sizeNote")}</p>
      </section>

      {leftovers && (
        <section id="sobras-secao" aria-labelledby="sobras" className="border-t border-border pt-6">
          <h2 id="sobras" className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("apps.leftoversTitle", { name: leftovers.name })}
          </h2>
          <p className="mt-2 text-xs text-muted">{t("apps.leftoversIntro")}</p>
          {leftovers.rows.length === 0 && (
            <p className="mt-3 text-sm text-muted">{t("apps.leftoversNone")}</p>
          )}
          <ul className="mt-3 flex flex-col gap-3">
            {leftovers.rows.map((r) => (
              <li key={r.path} className="text-sm">
                <div className="flex items-baseline justify-between gap-3">
                  <span className="selectable break-all" title={r.path}>
                    {r.path}
                  </span>
                  <span className="shrink-0 tabular-nums text-muted">
                    {formatBytes(r.bytes ?? 0, locale)}
                  </span>
                </div>
                <p className="text-xs text-muted">
                  {t(`apps.leftoversReason.${r.confidence}`)} ·{" "}
                  {t(`residues.confidence.${r.confidence}`)}
                </p>
                <button
                  className="mt-1 text-xs text-muted underline hover:text-text"
                  onClick={() => void openFolder(r.path)}
                >
                  {t("apps.openFolder")}
                </button>
              </li>
            ))}
          </ul>
          <Button className="mt-3" variant="secondary" onClick={() => setLeftovers(null)}>
            {t("apps.leftoversClose")}
          </Button>
        </section>
      )}

      <ConfirmDialog
        open={dialogOpen}
        onOpenChange={setDialogOpen}
        danger
        title={t("apps.confirmTitle", { name: pending?.name ?? "" })}
        description={t("apps.confirmBody")}
        confirmLabel={t("apps.confirmYes")}
        cancelLabel={t("apps.cancel")}
        onConfirm={() => void confirmUninstall()}
      >
        <p className="mt-3 text-xs text-muted">{t("apps.confirmNote")}</p>
      </ConfirmDialog>
    </section>
  );
}

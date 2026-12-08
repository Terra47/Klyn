import { useCallback, useEffect, useMemo, useState } from "react";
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

export function AppsPage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [apps, setApps] = useState<App[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<"all" | "win32" | "msix">("all");
  const [sort, setSort] = useState("size");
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
      if (found.status === "ok" && found.data.length > 0)
        setLeftovers({ name: pending.name, rows: found.data });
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
        (!q || `${a.name} ${a.publisher ?? ""}`.toLowerCase().includes(q)),
    );
    const size = (a: App) => a.estimatedSizeBytes ?? -1;
    return list.sort((x, y) =>
      sort === "size" ? size(y) - size(x) : x.name.localeCompare(y.name, locale),
    );
  }, [apps, query, kind, sort, locale]);
  const totalBytes = (apps ?? []).reduce((n, a) => n + (a.estimatedSizeBytes ?? 0), 0);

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
            </div>
            {shown.length === 0 ? (
              <p className="mt-6 text-sm text-muted">{t("apps.noMatch")}</p>
            ) : (
              <ul className="mt-4 divide-y divide-border border-y border-border">
                {shown.map((a, i) => (
                  <li
                    key={`${a.id}-${i}`}
                    className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-6 py-4 min-[900px]:grid-cols-[minmax(0,1fr)_7rem_auto]"
                  >
                    <div className="min-w-0">
                      <p className="truncate text-[0.95rem]" title={a.name}>
                        {a.name}
                      </p>
                      <p className="truncate text-xs text-muted">
                        {[a.publisher, a.version, t(`apps.kind.${a.kind}`)]
                          .filter(Boolean)
                          .join(" · ")}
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
                        <p
                          className="selectable truncate text-xs text-muted/70"
                          title={a.installLocation}
                        >
                          {a.installLocation}
                        </p>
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
                ))}
              </ul>
            )}
          </>
        )}
        <p className="mt-3 max-w-2xl text-xs text-muted">{t("apps.sizeNote")}</p>
      </section>

      {leftovers && (
        <section aria-labelledby="sobras" className="border-t border-border pt-6">
          <h2 id="sobras" className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("apps.leftoversTitle", { name: leftovers.name })}
          </h2>
          <p className="mt-2 text-xs text-muted">{t("apps.leftoversIntro")}</p>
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

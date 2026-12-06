import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type InstalledAppDto as App, type UninstallReviewDto } from "../bindings";
import { Button } from "../components/ui/Button";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { useToast } from "../components/ui/Toast";
import { SearchField } from "../components/ui/SearchField";
import { formatBytes, formatNumber } from "../format";

export function AppsPage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [apps, setApps] = useState<App[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const toast = useToast();
  const [pending, setPending] = useState<UninstallReviewDto | null>(null);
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
    if (o.status === "succeeded") toast("success", t("apps.uninstalled", { name: pending.name }));
    else if (o.status === "skipped")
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
    if (!apps) return [];
    if (!q) return apps;
    return apps.filter((a) => `${a.name} ${a.publisher ?? ""}`.toLowerCase().includes(q));
  }, [apps, query]);

  return (
    <section className="flex flex-col gap-6">
      <header>
        <h1 className="text-2xl font-semibold tracking-tight">{t("modules.apps.name")}</h1>
        <p className="mt-1 text-muted">{t("apps.intro")}</p>
      </header>

      {error && (
        <p role="alert" className="rounded-lg border border-border bg-surface p-4 text-sm">
          {t("apps.error", { reason: error })}
        </p>
      )}

      <section aria-labelledby="lista" className="rounded-lg border border-border bg-surface p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 id="lista" className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("apps.list")}
            {apps && ` · ${formatNumber(shown.length, locale)}`}
          </h2>
          <SearchField
            label={t("apps.search")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="w-64"
          />
        </div>
        {apps === null ? (
          <p className="mt-3 text-sm text-muted">{error ? "" : t("cpu.waiting")}</p>
        ) : shown.length === 0 ? (
          <p className="mt-3 text-sm text-muted">{t("apps.empty")}</p>
        ) : (
          <div className="mt-3 overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="text-xs text-muted">
                  <th className="py-1 pr-3 font-medium">{t("apps.colName")}</th>
                  <th className="py-1 pr-3 font-medium">{t("apps.colVersion")}</th>
                  <th className="py-1 pr-3 font-medium">{t("apps.colPublisher")}</th>
                  <th className="py-1 pr-3 font-medium">{t("apps.colKind")}</th>
                  <th className="py-1 pr-3 text-right font-medium">{t("apps.colSize")}</th>
                  <th className="py-1 text-right font-medium">
                    <span className="sr-only">{t("apps.colActions")}</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {shown.map((a, i) => (
                  <tr key={`${a.name}-${a.version ?? ""}-${i}`} className="border-t border-border">
                    <td className="py-1.5 pr-3">
                      {a.name}
                      {a.installLocation && (
                        <span className="block break-all text-xs text-muted">
                          {a.installLocation}
                        </span>
                      )}
                    </td>
                    <td className="py-1.5 pr-3 text-muted">{a.version ?? "—"}</td>
                    <td className="py-1.5 pr-3 text-muted">{a.publisher ?? "—"}</td>
                    <td className="py-1.5 pr-3">
                      <span className="rounded border border-border px-1.5 py-0.5 text-xs">
                        {t(`apps.kind.${a.kind}`)}
                      </span>
                    </td>
                    <td className="py-1.5 pr-3 text-right tabular-nums text-muted">
                      {a.estimatedSizeBytes == null
                        ? "—"
                        : formatBytes(a.estimatedSizeBytes, locale)}
                    </td>
                    <td className="py-1.5 text-right">
                      <Button
                        variant="secondary"
                        disabled={busy}
                        aria-label={t("apps.uninstallAria", { name: a.name })}
                        onClick={() => void askToUninstall(a)}
                      >
                        {t("apps.uninstall")}
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <p className="mt-3 text-xs text-muted">{t("apps.sizeNote")}</p>
      </section>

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

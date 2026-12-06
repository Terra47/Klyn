import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type InstalledAppDto as App } from "../bindings";
import { SearchField } from "../components/ui/SearchField";
import { formatBytes, formatNumber } from "../format";

export function AppsPage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [apps, setApps] = useState<App[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");

  useEffect(() => {
    let alive = true;
    void commands.listInstalledApps().then((r) => {
      if (!alive) return;
      if (r.status === "ok") setApps(r.data);
      else setError(r.error);
    });
    return () => {
      alive = false;
    };
  }, []);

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
                  <th className="py-1 text-right font-medium">{t("apps.colSize")}</th>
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
                    <td className="py-1.5 text-right tabular-nums text-muted">
                      {a.estimatedSizeBytes == null
                        ? "—"
                        : formatBytes(a.estimatedSizeBytes, locale)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <p className="mt-3 text-xs text-muted">{t("apps.sizeNote")}</p>
      </section>
    </section>
  );
}

import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ProcessDto_Deserialize as Process } from "../bindings";
import { Column, DataTable } from "../components/ui/DataTable";
import { SearchField } from "../components/ui/SearchField";
import { formatBytes } from "../format";
import { filterProcesses, HIGH_MEMORY_BYTES, isHighMemory } from "../lib/processes";

/** Atualização da lista enquanto a janela está visível. */
const REFRESH_MS = 3000;

export function PerformancePage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [rows, setRows] = useState<Process[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");

  const load = useCallback(async () => {
    const result = await commands.listProcesses();
    if (result.status === "ok") {
      setRows(result.data as Process[]);
      setError(null);
    } else {
      setError(result.error);
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void load();
    }, REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [load]);

  const filtered = useMemo(() => filterProcesses(rows ?? [], query), [rows, query]);
  const dash = "—";

  const columns: Column<Process>[] = [
    {
      id: "name",
      header: t("performance.name"),
      sortValue: (r) => r.name.toLowerCase(),
      cell: (r) => (
        <span title={r.path ?? undefined} className={isHighMemory(r) ? "font-semibold" : ""}>
          {r.name}
        </span>
      ),
    },
    {
      id: "pid",
      header: t("performance.pid"),
      align: "right",
      sortValue: (r) => r.pid,
      cell: (r) => r.pid,
    },
    {
      id: "memory",
      header: t("performance.memory"),
      align: "right",
      sortValue: (r) => r.workingSetBytes ?? -1,
      cell: (r) =>
        r.workingSetBytes == null ? (
          <span className="text-muted" title={r.partlyDenied ? t("performance.denied") : undefined}>
            {r.partlyDenied ? t("performance.deniedShort") : dash}
          </span>
        ) : (
          formatBytes(r.workingSetBytes, locale)
        ),
    },
    {
      id: "threads",
      header: t("performance.threads"),
      align: "right",
      sortValue: (r) => r.threads ?? -1,
      cell: (r) => r.threads ?? dash,
    },
    {
      id: "flag",
      header: t("performance.flag"),
      cell: (r) => (isHighMemory(r) ? t("performance.highMemory") : ""),
    },
  ];

  return (
    <section className="flex flex-col gap-4">
      <header>
        <h1 className="text-2xl font-semibold tracking-tight">{t("modules.performance.name")}</h1>
        <p className="mt-1 text-muted">{t("modules.performance.description")}</p>
      </header>

      <div className="flex flex-wrap items-center gap-3">
        <SearchField
          label={t("performance.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="w-full max-w-sm"
        />
        <p className="text-sm text-muted" aria-live="polite">
          {rows === null
            ? t("performance.loading")
            : t("performance.count", { shown: filtered.length, total: rows.length })}
        </p>
      </div>

      {error ? (
        <p className="rounded-lg border border-border p-4 text-sm">
          {t("performance.error")} · {error}
        </p>
      ) : (
        <DataTable
          caption={t("performance.caption")}
          columns={columns}
          rows={filtered}
          rowKey={(r) => String(r.pid)}
          height={480}
        />
      )}

      <p className="text-xs text-muted">
        {t("performance.criterion", { limit: formatBytes(HIGH_MEMORY_BYTES, locale) })}
      </p>
    </section>
  );
}

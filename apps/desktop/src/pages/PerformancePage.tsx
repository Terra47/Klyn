import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ProcessDto_Deserialize as Process } from "../bindings";
import { Button } from "../components/ui/Button";
import { Column, DataTable } from "../components/ui/DataTable";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { SearchField } from "../components/ui/SearchField";
import { formatBytes } from "../format";
import { filterProcesses, HIGH_MEMORY_BYTES, isHighMemory } from "../lib/processes";
import { PageTitle } from "../components/ui/Page";
import { LineChart } from "../components/ui/LineChart";
import { useSnapshot } from "../lib/snapshot";
import { TemperaturePanel } from "./TemperaturePanel";
import { useEndProcess } from "../lib/useEndProcess";

/** Atualização da lista enquanto a janela está visível. */
const REFRESH_MS = 3000;
/** Janelas dos gráficos: "Tempo real" (fluxo curto e ágil) e "Últimos 120 s". */
const CHART_WINDOWS = { live: 30, last: 120 } as const;
type ChartWindow = keyof typeof CHART_WINDOWS;
const WINDOW_KEY = "klyn.chartWindow";

function savedWindow(): ChartWindow {
  try {
    const v = localStorage.getItem(WINDOW_KEY);
    return v === "live" || v === "last" ? v : "last";
  } catch {
    return "last";
  }
}

export function PerformancePage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [rows, setRows] = useState<Process[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const { history } = useSnapshot();
  const [win, setWin] = useState<ChartWindow>(() => savedWindow());
  const seconds = CHART_WINDOWS[win],
    live = win === "live",
    charts = [
      ["chartsCpu", history.cpu],
      ["chartsMemory", history.memory],
      ["chartsGpu", history.gpu],
    ] as const;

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

  const { ask: askToEnd, dialog: endDialog } = useEndProcess(() => void load());

  const dash = "—";
  const filtered = useMemo(() => filterProcesses(rows ?? [], query), [rows, query]);

  const columns: Column<Process>[] = [
    {
      id: "name",
      header: t("performance.name"),
      sortValue: (r) => r.name.toLowerCase(),
      cell: (r) => (
        <span title={r.path ?? undefined} className={isHighMemory(r) ? "font-semibold" : ""}>
          {r.name}
          {r.highCpuSeconds != null && (
            <span className="ml-2 text-xs text-muted" title={t("performance.highCpuRule")}>
              {t("performance.highCpu", {
                minutes: Math.max(1, Math.floor(r.highCpuSeconds / 60)),
              })}
            </span>
          )}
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
      id: "cpu",
      header: t("performance.cpu"),
      align: "right",
      sortValue: (r) => r.cpuPercent ?? -1,
      cell: (r) =>
        r.cpuPercent == null ? (
          <span
            className="text-muted"
            title={r.partlyDenied ? t("performance.denied") : t("performance.cpuWarming")}
          >
            {dash}
          </span>
        ) : (
          `${r.cpuPercent.toLocaleString(locale, { maximumFractionDigits: 1, minimumFractionDigits: 1 })} %`
        ),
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
      id: "action",
      header: "",
      align: "right",
      cell: (r) =>
        r.protected ? (
          <span className="px-2 text-xs text-muted" title={t("performance.protectedWhy")}>
            {t("performance.protected")}
          </span>
        ) : (
          <Button
            variant="ghost"
            className="px-2 py-1"
            aria-label={t("performance.endAria", { name: r.name, pid: r.pid })}
            onClick={() => void askToEnd(r.pid)}
          >
            {t("performance.end")}
          </Button>
        ),
    },
    {
      id: "flag",
      header: t("performance.flag"),
      cell: (r) => (isHighMemory(r) ? t("performance.highMemory") : ""),
    },
  ];

  return (
    <section className="flex flex-col gap-8">
      <PageTitle
        title={t("modules.performance.name")}
        lead={t("modules.performance.description")}
      />

      <TemperaturePanel />

      <div className="max-w-sm">
        <SegmentedControl
          label={t("performance.chartWindow")}
          options={(["live", "last"] as const).map((w) => ({
            value: w,
            label: t(`performance.chartWindows.${w}`),
          }))}
          value={win}
          onValueChange={(w) => {
            setWin(w);
            try {
              localStorage.setItem(WINDOW_KEY, w);
            } catch {
              /* sem armazenamento: a escolha vale só nesta sessão */
            }
          }}
        />
      </div>

      <div className="grid gap-8 lg:grid-cols-3">
        {charts.map(([key, values]) => {
          const title = live
            ? t(`performance.liveTitle.${key}`)
            : t(`dashboard.${key}`, { seconds });
          const current = values[values.length - 1];
          return (
            <div key={key}>
              <div className="mb-2 flex items-baseline justify-between gap-3">
                <h2 className="text-xs font-medium uppercase tracking-widest text-muted">
                  {title}
                </h2>
                <span className="text-xl font-semibold tabular-nums">
                  {current == null ? dash : `${Math.round(current)} %`}
                </span>
              </div>
              <LineChart
                label={title}
                times={history.times}
                values={values}
                unit="%"
                yRange={[0, 100]}
                height={140}
                windowSeconds={seconds}
                timeAxis={live ? "none" : "relative"}
                nowLabel={t("performance.now")}
              />
            </div>
          );
        })}
      </div>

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
        <p className="border-l-2 border-text pl-4 text-sm">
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

      {endDialog}

      <p className="text-xs text-muted">
        {t("performance.criterion", { limit: formatBytes(HIGH_MEMORY_BYTES, locale) })}
      </p>
    </section>
  );
}

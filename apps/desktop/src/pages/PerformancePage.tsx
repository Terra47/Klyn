import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type EndReviewDto_Deserialize as EndReview,
  type ProcessDto_Deserialize as Process,
} from "../bindings";
import { Button } from "../components/ui/Button";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { useToast } from "../components/ui/Toast";
import { Column, DataTable } from "../components/ui/DataTable";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { SearchField } from "../components/ui/SearchField";
import { formatBytes } from "../format";
import { filterProcesses, HIGH_MEMORY_BYTES, isHighMemory } from "../lib/processes";
import { PageTitle } from "../components/ui/Page";
import { LineChart } from "../components/ui/LineChart";
import { useSnapshot } from "../lib/snapshot";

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
  const toast = useToast();
  const { history } = useSnapshot();
  const [win, setWin] = useState<ChartWindow>(() => savedWindow());
  const seconds = CHART_WINDOWS[win],
    charts = [
      ["chartsCpu", history.cpu],
      ["chartsMemory", history.memory],
      ["chartsGpu", history.gpu],
    ] as const;
  const [pending, setPending] = useState<EndReview | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);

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

  // 1) Pergunta à política; 2) mostra a confirmação (comum ou reforçada) ou a recusa.
  async function askToEnd(p: Process) {
    const result = await commands.reviewEndProcess(p.pid);
    if (result.status === "error") {
      toast("failure", `${t("performance.endFailed")} · ${result.error}`);
      return;
    }
    const review = result.data as EndReview;
    if (review.verdict === "deny") {
      toast(
        "failure",
        t("performance.refused", { name: review.name, reason: reasonText(review.reason) }),
      );
      return;
    }
    setPending(review);
    setDialogOpen(true);
  }

  function reasonText(code: string | null | undefined): string {
    if (!code) return "";
    return t(`performance.reasons.${code}`, { defaultValue: code });
  }

  async function confirmEnd() {
    if (!pending) return;
    const result = await commands.endProcess(pending.pid, pending.verdict === "confirm");
    if (result.status === "error") {
      toast("failure", `${t("performance.endFailed")} · ${result.error}`);
      return;
    }
    const o = result.data;
    if (o.status === "succeeded") {
      toast("success", t("performance.ended", { name: pending.name }));
    } else {
      const why = o.failure
        ? t(`performance.failures.${o.failure}`, { defaultValue: o.failure })
        : "";
      toast("failure", `${t("performance.notEnded", { name: pending.name })} ${why}`.trim());
    }
    if (!o.journaled) toast("partial", t("performance.notJournaled"));
    void load();
  }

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
            onClick={() => void askToEnd(r)}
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
        {charts.map(([key, values]) => (
          <div key={key}>
            <h2 className="mb-2 text-xs font-medium uppercase tracking-widest text-muted">
              {t(`dashboard.${key}`, { seconds })}
            </h2>
            <LineChart
              label={t(`dashboard.${key}`, { seconds })}
              times={history.times}
              values={values}
              unit="%"
              yRange={[0, 100]}
              height={140}
              windowSeconds={seconds}
            />
          </div>
        ))}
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

      <ConfirmDialog
        open={dialogOpen}
        onOpenChange={setDialogOpen}
        danger
        title={t("performance.confirmTitle", { name: pending?.name ?? "" })}
        description={
          pending?.verdict === "confirm"
            ? t("performance.confirmStrong", { reason: reasonText(pending.reason) })
            : t("performance.confirmBody")
        }
        confirmLabel={
          pending?.verdict === "confirm" ? t("performance.endAnyway") : t("performance.end")
        }
        cancelLabel={t("performance.cancel")}
        onConfirm={() => void confirmEnd()}
      >
        <p className="mt-3 text-xs text-muted">
          {t("performance.confirmDetail", { pid: pending?.pid ?? 0 })}
        </p>
      </ConfirmDialog>

      <p className="text-xs text-muted">
        {t("performance.criterion", { limit: formatBytes(HIGH_MEMORY_BYTES, locale) })}
      </p>
    </section>
  );
}

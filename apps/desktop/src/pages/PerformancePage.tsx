import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ProcessDto_Deserialize as Process } from "../bindings";
import { Column, DataTable, type Sort } from "../components/ui/DataTable";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Switch } from "../components/ui/Switch";
import { SearchField } from "../components/ui/SearchField";
import { formatBytes } from "../format";
import {
  applyProcessFilter,
  exeKey,
  filterProcesses,
  groupProcesses,
  HIGH_MEMORY_BYTES,
  isHighMemory,
  sortBy,
  type ProcessFilter,
  type ProcessGroup,
  type SortDir,
  type SortKey,
} from "../lib/processes";
import { useFocus } from "../lib/useFocus";
import { useProcessActions } from "../lib/useProcessActions";
import { GpuProcessesPanel } from "./GpuProcessesPanel";
import { isLinux } from "../lib/platform";
import { IoIndicators } from "../components/IoIndicators";
import { ProcessMenu } from "../components/ProcessMenu";
import { ChevronDown, ChevronRight } from "lucide-react";
import { PageTitle } from "../components/ui/Page";
import { LineChart } from "../components/ui/LineChart";
import { useSnapshot } from "../lib/snapshot";
import { GameSessionPanel } from "./GameSessionPanel";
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

const FILTER_KEY = "klyn.procFilter";
const GROUP_KEY = "klyn.procGroup";
const FILTERS: readonly ProcessFilter[] = ["apps", "all", "high", "focus"];
const SORT_KEYS: readonly SortKey[] = ["name", "pid", "cpu", "memory", "threads"];
/** Ordem inicial da tabela: quem mais usa memória primeiro. */
const DEFAULT_SORT: { key: SortKey; dir: SortDir } = { key: "memory", dir: "desc" };

function savedFilter(): ProcessFilter {
  try {
    const v = localStorage.getItem(FILTER_KEY);
    return FILTERS.find((f) => f === v) ?? "apps";
  } catch {
    return "apps";
  }
}

function savedGroup(): boolean {
  try {
    return localStorage.getItem(GROUP_KEY) === "1";
  } catch {
    return false;
  }
}

function remember(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* sem armazenamento: a escolha vale só nesta sessão */
  }
}

/** Linha da tabela: um processo (solto ou filho de grupo) ou o resumo de um grupo. */
type Row =
  { kind: "proc"; p: Process; child: boolean } | { kind: "group"; g: ProcessGroup; open: boolean };

export function PerformancePage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [rows, setRows] = useState<Process[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<ProcessFilter>(() => savedFilter());
  const [grouped, setGrouped] = useState<boolean>(() => savedGroup());
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [sort, setSort] = useState(DEFAULT_SORT);
  const { focus, setFocus } = useFocus();
  const [menuKey, setMenuKey] = useState<string | null>(null);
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
  const actions = useProcessActions(
    focus?.config,
    (config) => setFocus((f) => (f ? { ...f, config } : f)),
    () => void load(),
  );

  const dash = "-";
  const focusNames = useMemo(
    () =>
      new Set(
        [...(focus?.config.focusApps ?? []), ...(focus?.config.secondaryApps ?? [])].map(exeKey),
      ),
    [focus],
  );
  const filtered = useMemo(
    () => filterProcesses(applyProcessFilter(rows ?? [], filter, focusNames), query),
    [rows, filter, focusNames, query],
  );

  const tableRows = useMemo<Row[]>(() => {
    if (!grouped) {
      return sortBy(filtered, sort.key, sort.dir).map((p) => ({ kind: "proc", p, child: false }));
    }
    const out: Row[] = [];
    for (const g of sortBy(groupProcesses(filtered), sort.key, sort.dir)) {
      const [only] = g.members;
      if (g.members.length === 1 && only) {
        out.push({ kind: "proc", p: only, child: false });
        continue;
      }
      const isOpen = open.has(g.key);
      out.push({ kind: "group", g, open: isOpen });
      if (isOpen) {
        for (const p of sortBy(g.members, sort.key, sort.dir)) {
          out.push({ kind: "proc", p, child: true });
        }
      }
    }
    return out;
  }, [filtered, grouped, open, sort]);

  const toggleGroup = (key: string) =>
    setOpen((cur) => {
      const next = new Set(cur);
      if (!next.delete(key)) next.add(key);
      return next;
    });

  const rowKey = (r: Row) => (r.kind === "group" ? `g:${r.g.key}` : String(r.p.pid));
  const num = (v: number | null | undefined) => (v == null ? dash : v);
  const cpuText = (v: number) =>
    `${v.toLocaleString(locale, { maximumFractionDigits: 1, minimumFractionDigits: 1 })} %`;

  const columns: Column<Row>[] = [
    {
      id: "name",
      header: t("performance.name"),
      sortValue: (r) => (r.kind === "group" ? r.g.name : r.p.name).toLowerCase(),
      cell: (r) => {
        if (r.kind === "group") {
          const heavy = r.g.workingSetBytes != null && r.g.workingSetBytes >= HIGH_MEMORY_BYTES;
          return (
            <button
              type="button"
              className={`inline-flex max-w-full items-center gap-1 text-left hover:text-text ${heavy ? "font-semibold" : ""}`}
              aria-expanded={r.open}
              aria-label={t(r.open ? "performance.collapseGroup" : "performance.expandGroup", {
                name: r.g.name,
              })}
              onClick={() => toggleGroup(r.g.key)}
            >
              {r.open ? (
                <ChevronDown aria-hidden="true" size={14} />
              ) : (
                <ChevronRight aria-hidden="true" size={14} />
              )}
              <span className="truncate">
                {r.g.name} ({r.g.members.length})
              </span>
            </button>
          );
        }
        const p = r.p;
        return (
          <span title={p.path ?? undefined} className={isHighMemory(p) ? "font-semibold" : ""}>
            {p.name}
            {p.frozen && (
              <span className="ml-2 text-xs text-muted">{t("performance.actions.frozenTag")}</span>
            )}
            {p.efficiency && (
              <span className="ml-2 text-xs text-muted">
                {t("performance.actions.efficiencyTag")}
              </span>
            )}
            {p.highCpuSeconds != null && (
              <span className="ml-2 text-xs text-muted" title={t("performance.highCpuRule")}>
                {t("performance.highCpu", {
                  minutes: Math.max(1, Math.floor(p.highCpuSeconds / 60)),
                })}
              </span>
            )}
          </span>
        );
      },
    },
    {
      id: "pid",
      header: t("performance.pid"),
      align: "right",
      sortValue: (r) => (r.kind === "group" ? 0 : r.p.pid),
      cell: (r) => (r.kind === "group" ? <span className="text-muted">{dash}</span> : r.p.pid),
    },
    {
      id: "cpu",
      header: t("performance.cpu"),
      align: "right",
      sortValue: (r) => (r.kind === "group" ? r.g.cpuPercent : r.p.cpuPercent) ?? -1,
      cell: (r) => {
        const v = r.kind === "group" ? r.g.cpuPercent : r.p.cpuPercent;
        if (v != null) return cpuText(v);
        const denied = r.kind === "proc" && r.p.partlyDenied;
        return (
          <span
            className="text-muted"
            title={denied ? t("performance.denied") : t("performance.cpuWarming")}
          >
            {dash}
          </span>
        );
      },
    },
    {
      id: "memory",
      header: t("performance.memory"),
      align: "right",
      sortValue: (r) => (r.kind === "group" ? r.g.workingSetBytes : r.p.workingSetBytes) ?? -1,
      cell: (r) => {
        const v = r.kind === "group" ? r.g.workingSetBytes : r.p.workingSetBytes;
        if (v != null) return formatBytes(v, locale);
        const denied = r.kind === "proc" && r.p.partlyDenied;
        return (
          <span className="text-muted" title={denied ? t("performance.denied") : undefined}>
            {denied ? t("performance.deniedShort") : dash}
          </span>
        );
      },
    },
    {
      id: "threads",
      header: t("performance.threads"),
      align: "right",
      sortValue: (r) => (r.kind === "group" ? r.g.threads : r.p.threads) ?? -1,
      cell: (r) => num(r.kind === "group" ? r.g.threads : r.p.threads),
    },
    {
      id: "action",
      header: "",
      align: "right",
      cell: (r) => {
        if (r.kind === "group") return null;
        const p = r.p;
        const k = String(p.pid);
        return (
          <ProcessMenu
            p={p}
            open={menuKey === k}
            onOpenChange={(o) => setMenuKey(o ? k : null)}
            focusConfig={focus?.config}
            onAction={actions.run}
            onFocusList={actions.toggleFocusList}
            onEnd={(x) => void askToEnd(x.pid)}
          />
        );
      },
    },
    {
      id: "flag",
      header: t("performance.flag"),
      cell: (r) => {
        const heavy =
          r.kind === "group"
            ? r.g.workingSetBytes != null && r.g.workingSetBytes >= HIGH_MEMORY_BYTES
            : isHighMemory(r.p);
        return heavy ? t("performance.highMemory") : "";
      },
    },
  ];

  const tableSort: Sort = { id: sort.key, dir: sort.dir };
  const onSort = (next: Sort) => {
    if (!next) return setSort(DEFAULT_SORT);
    const key = SORT_KEYS.find((k) => k === next.id);
    if (key) setSort({ key, dir: next.dir });
  };

  return (
    <section className="flex flex-col gap-8">
      <PageTitle
        title={t("modules.performance.name")}
        lead={t("modules.performance.description")}
      />

      <TemperaturePanel />

      <GameSessionPanel />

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

      <IoIndicators />

      {isLinux() && <GpuProcessesPanel />}

      <div className="flex flex-wrap items-center gap-3">
        <SearchField
          label={t("performance.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="w-full max-w-sm"
        />
        <SegmentedControl
          label={t("performance.filter")}
          options={FILTERS.map((f) => ({ value: f, label: t(`performance.filters.${f}`) }))}
          value={filter}
          onValueChange={(f) => {
            setFilter(f);
            remember(FILTER_KEY, f);
          }}
        />
        <Switch
          label={t("performance.group")}
          checked={grouped}
          onCheckedChange={(v) => {
            setGrouped(v);
            remember(GROUP_KEY, v ? "1" : "0");
          }}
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
          rows={tableRows}
          rowKey={rowKey}
          rowClassName={(r) => (r.kind === "group" ? "bg-surface-2" : r.child ? "text-muted" : "")}
          sort={tableSort}
          onSortChange={onSort}
          presorted
          onRowActivate={(r) => {
            if (r.kind === "proc") setMenuKey(String(r.p.pid));
          }}
          height={480}
        />
      )}

      {endDialog}
      {actions.dialog}

      <p className="text-xs text-muted">
        {t("performance.criterion", { limit: formatBytes(HIGH_MEMORY_BYTES, locale) })}
      </p>
    </section>
  );
}

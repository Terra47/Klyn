import { ChevronDown, ChevronRight } from "lucide-react";
import { Fragment, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { FocusConfigDto, ProcessDto_Deserialize as Process } from "../bindings";
import { formatBytes, formatNumber } from "../format";
import {
  GROWTH_WINDOW_MINUTES,
  STABLE_DELTA_BYTES,
  groupGrowthState,
  groupProcesses,
  growthState,
  type GrowthState,
  type ProcessGroup,
} from "../lib/processes";
import { useProcessActions } from "../lib/useProcessActions";
import { ProcessMenu } from "./ProcessMenu";

const TOP_GROUPS = 15;

/** Memória que o grupo ocupa: privada, ou a residente quando o Windows negou a privada. */
const weight = (g: ProcessGroup) => g.privateBytes ?? g.workingSetBytes ?? 0;

function GrowthCell({ state, locale }: { state: GrowthState; locale: string }) {
  const { t } = useTranslation();
  const size = (b: number) => formatBytes(Math.abs(b), locale);
  switch (state.kind) {
    case "leak":
      return (
        <span className="inline-block border border-text px-1.5 py-0.5 text-xs font-medium">
          {t("memory.leakBadge", {
            size: size(state.bytesPerMinute * GROWTH_WINDOW_MINUTES),
            minutes: GROWTH_WINDOW_MINUTES,
          })}
        </span>
      );
    case "collecting":
      return (
        <span className="text-xs text-muted" title={t("memory.collectingWhy")}>
          {t("memory.collecting", { minutes: formatNumber(Math.floor(state.minutes), locale) })}
        </span>
      );
    case "delta":
      return (
        <span className="text-xs text-muted">
          {Math.abs(state.bytes) < STABLE_DELTA_BYTES
            ? t("memory.stable")
            : `${state.bytes > 0 ? "+" : "−"}${size(state.bytes)}`}
        </span>
      );
    default:
      return <span className="text-xs text-muted">-</span>;
  }
}

type Props = {
  procs: readonly Process[];
  locale: string;
  focusConfig: FocusConfigDto | undefined;
  onFocusConfig: (cfg: FocusConfigDto) => void;
  onEnd: (pid: number) => void;
  onChanged: () => void;
};

/**
 * Consumo por processo, agrupado por executável (um navegador com 20 processos vira uma linha).
 * O indício de vazamento continua sendo calculado por PID; se só um filho vaza, a linha do app
 * mostra o alerta e, ao expandir, o PID que vaza fica marcado.
 */
export function MemoryProcessTable({
  procs,
  locale,
  focusConfig,
  onFocusConfig,
  onEnd,
  onChanged,
}: Props) {
  const { t } = useTranslation();
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const [menu, setMenu] = useState<number | null>(null);
  const actions = useProcessActions(focusConfig, onFocusConfig, onChanged);

  const groups = useMemo(
    () =>
      groupProcesses(procs.filter((p) => (p.privateBytes ?? p.workingSetBytes) != null))
        .sort((a, b) => weight(b) - weight(a))
        .slice(0, TOP_GROUPS),
    [procs],
  );

  const toggle = (key: string) =>
    setOpen((cur) => {
      const next = new Set(cur);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  const bytes = (n: number | null) => (n == null ? "-" : formatBytes(n, locale));

  const procRow = (p: Process, child: boolean) => (
    <tr key={p.pid} className={`border-t border-border ${child ? "text-muted" : ""}`}>
      <td className={`py-2 pr-3 ${child ? "pl-6" : ""}`}>
        {p.name} <span className="text-xs text-muted">({p.pid})</span>
      </td>
      <td className="py-2 pr-3 text-right tabular-nums">{bytes(p.privateBytes ?? null)}</td>
      <td className="py-2 pr-3 text-right tabular-nums">{bytes(p.workingSetBytes ?? null)}</td>
      <td className="py-2 pr-3">
        <GrowthCell state={growthState(p)} locale={locale} />
      </td>
      <td className="py-2 text-right">
        <ProcessMenu
          p={p}
          open={menu === p.pid}
          onOpenChange={(o) => setMenu(o ? p.pid : null)}
          focusConfig={focusConfig}
          onAction={actions.run}
          onFocusList={actions.toggleFocusList}
          onEnd={(x) => onEnd(x.pid)}
        />
      </td>
    </tr>
  );

  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left text-sm">
        <thead>
          <tr className="text-xs text-muted">
            <th className="py-1 pr-3 font-medium">{t("memory.colName")}</th>
            <th className="py-1 pr-3 text-right font-medium">{t("memory.colPrivate")}</th>
            <th className="py-1 pr-3 text-right font-medium">{t("memory.colWorking")}</th>
            <th className="py-1 pr-3 font-medium">{t("memory.colGrowth")}</th>
            <th className="py-1 text-right font-medium">
              <span className="sr-only">{t("memory.colAction")}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {groups.map((g) => {
            const [only] = g.members;
            if (g.members.length === 1 && only) return procRow(only, false);
            const isOpen = open.has(g.key);
            const members = [...g.members].sort(
              (a, b) =>
                (b.privateBytes ?? b.workingSetBytes ?? 0) -
                (a.privateBytes ?? a.workingSetBytes ?? 0),
            );
            return (
              <Fragment key={g.key}>
                <tr className="border-t border-border bg-surface-2">
                  <td className="py-2 pr-3">
                    <button
                      type="button"
                      className="inline-flex items-center gap-1 text-left hover:text-text"
                      aria-expanded={isOpen}
                      aria-label={t(
                        isOpen ? "performance.collapseGroup" : "performance.expandGroup",
                        { name: g.name },
                      )}
                      onClick={() => toggle(g.key)}
                    >
                      {isOpen ? (
                        <ChevronDown aria-hidden="true" size={14} />
                      ) : (
                        <ChevronRight aria-hidden="true" size={14} />
                      )}
                      {g.name} ({g.members.length})
                    </button>
                  </td>
                  <td className="py-2 pr-3 text-right tabular-nums">{bytes(g.privateBytes)}</td>
                  <td className="py-2 pr-3 text-right tabular-nums">{bytes(g.workingSetBytes)}</td>
                  <td className="py-2 pr-3">
                    <GrowthCell state={groupGrowthState(g.members)} locale={locale} />
                  </td>
                  <td />
                </tr>
                {isOpen && members.map((p) => procRow(p, true))}
              </Fragment>
            );
          })}
        </tbody>
      </table>
      {actions.dialog}
    </div>
  );
}

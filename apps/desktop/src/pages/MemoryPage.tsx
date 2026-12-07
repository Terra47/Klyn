import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type MemoryDetailDto_Deserialize as Detail,
  type ProcessDto_Serialize as Proc,
} from "../bindings";
import { formatBytes, formatNumber } from "../format";

type Reading = Detail["standbyBytes"];

/** Número que pode ter virado `null` na ponte (NaN): mostra "—" em vez de inventar. */
const fmt = (n: number | null, locale: string) => (n == null ? "—" : formatBytes(n, locale));

function Stat({
  label,
  hint,
  value,
  reading,
  locale,
}: {
  label: string;
  hint: string;
  value?: number | null;
  reading?: Reading;
  locale: string;
}) {
  const { t } = useTranslation();
  const v = reading ? (reading.value ?? null) : (value ?? null);
  return (
    <div className="rounded-lg border border-border bg-surface p-4">
      <p className="text-xs font-medium uppercase tracking-widest text-muted">{label}</p>
      <p className="mt-2 text-xl font-medium">
        {v == null ? (
          <span className="text-muted" title={reading?.unavailableReason ?? undefined}>
            {t("cpu.unavailable")}
          </span>
        ) : (
          formatBytes(v, locale)
        )}
      </p>
      <p className="mt-1 text-xs text-muted">{hint}</p>
      {v == null && reading?.unavailableReason && (
        <p className="mt-2 break-words text-xs text-muted">{reading.unavailableReason}</p>
      )}
    </div>
  );
}

export function MemoryPage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [detail, setDetail] = useState<Detail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [procs, setProcs] = useState<Proc[] | null>(null);

  useEffect(() => {
    let alive = true;
    const load = async () => {
      if (document.hidden) return;
      const [result, list] = await Promise.all([commands.memoryDetail(), commands.listProcesses()]);
      if (!alive) return;
      if (result.status === "ok") {
        setDetail(result.data);
        setError(null);
      } else {
        setError(result.error);
      }
      if (list.status === "ok") setProcs(list.data);
    };
    void load();
    const timer = window.setInterval(() => void load(), 5000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);

  const commitPct = detail?.commitPercent ?? null;
  const paging = detail?.pagesInputPerSec.value ?? null;
  const top = (procs ?? [])
    .filter((p) => (p.privateBytes ?? p.workingSetBytes) != null)
    .sort(
      (a, b) =>
        (b.privateBytes ?? b.workingSetBytes ?? 0) - (a.privateBytes ?? a.workingSetBytes ?? 0),
    )
    .slice(0, 15);

  return (
    <section className="flex flex-col gap-6">
      <header>
        <h1 className="text-2xl font-semibold tracking-tight">{t("modules.memory.name")}</h1>
        <p className="mt-1 text-muted">{t("memory.intro")}</p>
      </header>

      {error && (
        <p role="alert" className="rounded-lg border border-border bg-surface p-4 text-sm">
          {t("memory.error", { reason: error })}
        </p>
      )}

      <section
        aria-labelledby="situacao"
        className="rounded-lg border border-border bg-surface p-5"
      >
        <h2 id="situacao" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("memory.situation")}
        </h2>
        {detail === null ? (
          <p className="mt-3 text-sm text-muted">{t("cpu.waiting")}</p>
        ) : (
          <>
            <p className="mt-3 text-lg font-medium">{t(`memory.level.${detail.level}`)}</p>
            {detail.reasons.length > 0 && (
              <ul className="mt-2 flex flex-col gap-1 text-sm">
                {detail.reasons.map((r) => (
                  <li key={r.code}>
                    {t(`memory.reason.${r.code}`, {
                      value: formatNumber(r.value ?? 0, locale),
                      threshold: formatNumber(r.threshold ?? 0, locale),
                    })}
                  </li>
                ))}
              </ul>
            )}
            <p className="mt-3 text-xs text-muted">{t("memory.rules")}</p>
          </>
        )}
      </section>

      {detail && (
        <>
          <section
            aria-labelledby="commit"
            className="rounded-lg border border-border bg-surface p-5"
          >
            <h2 id="commit" className="text-xs font-medium uppercase tracking-widest text-muted">
              {t("memory.commit")}
            </h2>
            <p className="mt-2 text-lg font-medium">
              {fmt(detail.commitTotalBytes, locale)} / {fmt(detail.commitLimitBytes, locale)}
              {commitPct != null && (
                <span className="ml-2 text-sm text-muted">
                  ({formatNumber(commitPct, locale)} %)
                </span>
              )}
            </p>
            <div
              className="mt-3 h-2 w-full overflow-hidden rounded-full bg-border"
              role="progressbar"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={commitPct ?? 0}
              aria-label={t("memory.commit")}
            >
              <div className="h-full bg-text" style={{ width: `${commitPct ?? 0}%` }} />
            </div>
            <p className="mt-3 text-xs text-muted">
              {t("memory.commitWhy", { peak: fmt(detail.commitPeakBytes, locale) })}
            </p>
          </section>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
            <Stat
              label={t("memory.available")}
              hint={t("memory.availableWhy")}
              value={detail.availableBytes}
              locale={locale}
            />
            <Stat
              label={t("memory.standby")}
              hint={t("memory.standbyWhy")}
              reading={detail.standbyBytes}
              locale={locale}
            />
            <Stat
              label={t("memory.free")}
              hint={t("memory.freeWhy")}
              reading={detail.freeBytes}
              locale={locale}
            />
            <Stat
              label={t("memory.modified")}
              hint={t("memory.modifiedWhy")}
              reading={detail.modifiedBytes}
              locale={locale}
            />
            <Stat
              label={t("memory.compressed")}
              hint={t("memory.compressedWhy")}
              reading={detail.compressedBytes}
              locale={locale}
            />
            <Stat
              label={t("memory.cache")}
              hint={t("memory.cacheWhy")}
              value={detail.systemCacheBytes}
              locale={locale}
            />
            <Stat
              label={t("memory.kernelPaged")}
              hint={t("memory.kernelWhy")}
              value={detail.kernelPagedBytes}
              locale={locale}
            />
            <Stat
              label={t("memory.kernelNonPaged")}
              hint={t("memory.kernelWhy")}
              value={detail.kernelNonpagedBytes}
              locale={locale}
            />
            <div className="rounded-lg border border-border bg-surface p-4">
              <p className="text-xs font-medium uppercase tracking-widest text-muted">
                {t("memory.paging")}
              </p>
              <p className="mt-2 text-xl font-medium">
                {paging == null ? (
                  <span
                    className="text-muted"
                    title={detail.pagesInputPerSec.unavailableReason ?? undefined}
                  >
                    {t("cpu.unavailable")}
                  </span>
                ) : (
                  `${formatNumber(paging, locale)} ${t("memory.pagesPerSecond")}`
                )}
              </p>
              <p className="mt-1 text-xs text-muted">{t("memory.pagingWhy")}</p>
              {paging == null && detail.pagesInputPerSec.unavailableReason && (
                <p className="mt-2 break-words text-xs text-muted">
                  {detail.pagesInputPerSec.unavailableReason}
                </p>
              )}
            </div>
          </div>

          <section
            aria-labelledby="processos"
            className="rounded-lg border border-border bg-surface p-5"
          >
            <h2 id="processos" className="text-xs font-medium uppercase tracking-widest text-muted">
              {t("memory.processes")}
            </h2>
            <p className="mt-2 text-xs text-muted">{t("memory.processesWhy")}</p>
            {procs === null ? (
              <p className="mt-3 text-sm text-muted">{t("cpu.waiting")}</p>
            ) : (
              <div className="mt-3 overflow-x-auto">
                <table className="w-full text-left text-sm">
                  <thead>
                    <tr className="text-xs text-muted">
                      <th className="py-1 pr-3 font-medium">{t("memory.colName")}</th>
                      <th className="py-1 pr-3 text-right font-medium">{t("memory.colPrivate")}</th>
                      <th className="py-1 pr-3 text-right font-medium">{t("memory.colWorking")}</th>
                      <th className="py-1 font-medium">{t("memory.colGrowth")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {top.map((p) => (
                      <tr key={p.pid} className="border-t border-border">
                        <td className="py-1.5 pr-3">
                          {p.name} <span className="text-xs text-muted">({p.pid})</span>
                        </td>
                        <td className="py-1.5 pr-3 text-right tabular-nums">
                          {p.privateBytes == null ? "—" : fmt(p.privateBytes, locale)}
                        </td>
                        <td className="py-1.5 pr-3 text-right tabular-nums">
                          {p.workingSetBytes == null ? "—" : fmt(p.workingSetBytes, locale)}
                        </td>
                        <td className="py-1.5">
                          {p.growthBytesPerMinute != null && p.growthObservedMinutes != null ? (
                            <span className="rounded border border-border px-1.5 py-0.5 text-xs">
                              {t("memory.growing", {
                                rate: fmt(p.growthBytesPerMinute, locale),
                                minutes: formatNumber(p.growthObservedMinutes, locale),
                              })}
                            </span>
                          ) : (
                            <span className="text-xs text-muted">—</span>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            <p className="mt-3 text-xs text-muted">{t("memory.growthRule")}</p>
          </section>

          <section
            aria-labelledby="explica"
            className="rounded-lg border border-border bg-surface p-5 text-sm"
          >
            <h2 id="explica" className="text-xs font-medium uppercase tracking-widest text-muted">
              {t("memory.explainTitle")}
            </h2>
            <p className="mt-3">{t("memory.explainUsed")}</p>
            <p className="mt-2">{t("memory.explainNoClean")}</p>
            <p className="mt-2 text-xs text-muted">
              {t("memory.source", { source: detail.source })}
            </p>
          </section>
        </>
      )}
    </section>
  );
}

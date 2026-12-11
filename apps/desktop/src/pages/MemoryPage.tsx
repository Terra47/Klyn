import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type MemoryDetailDto_Deserialize as Detail,
  type ProcessDto_Deserialize as Proc,
  type ReliefCandidateDto,
} from "../bindings";
import { formatBytes, formatNumber } from "../format";
import { MemoryRing, type RingPiece } from "../components/MemoryRing";
import { Disclosure, PageTitle, Row, Section, UnavailableNote } from "../components/ui/Page";
import { ErrorState, LoadingState } from "../components/ui/states";
import { useSnapshot } from "../lib/snapshot";
import { useSmoothedValues } from "../lib/smooth";
import { useEndProcess } from "../lib/useEndProcess";
import { MemoryProcessTable } from "../components/MemoryProcessTable";
import { useFocus } from "../lib/useFocus";
import { isLinux } from "../lib/platform";
import { ReliefPanel } from "./ReliefPanel";
import { TrimPanel } from "./TrimPanel";

type Reading = Detail["standbyBytes"];

/** Número que pode ter virado `null` na ponte (NaN): mostra "-" em vez de inventar. */
const fmt = (n: number | null, locale: string) => (n == null ? "-" : formatBytes(n, locale));

/** Uma medida da memória como linha de lista. Sem leitura: motivo explícito, nunca número. */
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
    <Row
      label={label}
      hint={v == null && reading?.unavailableReason ? reading.unavailableReason : hint}
      value={
        v == null ? (
          <span className="text-muted" title={reading?.unavailableReason ?? undefined}>
            {t("cpu.unavailable")}
          </span>
        ) : (
          formatBytes(v, locale)
        )
      }
    />
  );
}

export function MemoryPage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const { snapshot } = useSnapshot();
  const [detail, setDetail] = useState<Detail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [procs, setProcs] = useState<Proc[] | null>(null);
  const [relief, setRelief] = useState<ReliefCandidateDto[] | null>(null);
  const { focus, setFocus } = useFocus();

  const reload = useRef<() => Promise<void>>(async () => {});
  const { ask: askToEnd, dialog: endDialog } = useEndProcess(() => void reload.current());

  useEffect(() => {
    let alive = true;
    const load = async () => {
      if (document.hidden) return;
      const [result, list, candidates] = await Promise.all([
        commands.memoryDetail(),
        commands.listProcesses(),
        commands.memoryReliefCandidates(),
      ]);
      if (!alive) return;
      if (result.status === "ok") {
        setDetail(result.data);
        setError(null);
      } else {
        setError(result.error);
      }
      if (list.status === "ok") setProcs(list.data as Proc[]);
      // A contagem do botão "Liberar memória" vem de uma leitura real feita agora.
      setRelief(candidates.status === "ok" ? candidates.data : null);
    };
    reload.current = load;
    void load();
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void load();
    }, 5000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);

  const commitPct = detail?.commitPercent ?? null;
  const paging = detail?.pagesInputPerSec.value ?? null;

  // Anel: em uso = total - disponível; o disponível se divide em cache e livre quando o Windows informa os dois.
  const total = detail?.physicalTotalBytes ?? snapshot?.memory.totalBytes ?? null;
  const avail = detail?.availableBytes ?? null;
  const free = detail?.freeBytes.value ?? null;
  const pieces: RingPiece[] = [];
  if (total != null && avail != null && total > 0) {
    pieces.push({
      key: "used",
      label: t("memory.ringUsed"),
      bytes: Math.max(0, total - avail),
      tone: "solid",
    });
    if (free != null && free <= avail) {
      pieces.push({
        key: "cache",
        label: t("memory.ringCache"),
        bytes: avail - free,
        tone: "soft",
      });
      pieces.push({ key: "free", label: t("memory.ringFree"), bytes: free, tone: "line" });
    } else {
      pieces.push({ key: "avail", label: t("memory.available"), bytes: avail, tone: "line" });
    }
  }
  // Um único conjunto de leituras (`detail`) alimenta o anel, o commit e a grade; o fluxo de
  // amostras do Painel só serve de reserva enquanto a primeira leitura detalhada não chega.
  const usedPct =
    total != null && avail != null && total > 0
      ? ((total - avail) / total) * 100
      : (snapshot?.memory.usedPercent.value ?? null);
  const [usedShown] = useSmoothedValues([usedPct]);

  return (
    <section className="flex flex-col gap-10">
      <PageTitle
        title={detail === null ? t("modules.memory.name") : t(`memory.level.${detail.level}`)}
        lead={t("memory.intro")}
      />

      {error && <ErrorState title={t("memory.error", { reason: error })} />}

      {detail === null && !error && <LoadingState title={t("cpu.waiting")} />}

      {detail && (
        <>
          <div className="grid items-center gap-12 min-[900px]:grid-cols-[18rem_1fr]">
            {pieces.length > 0 ? (
              <MemoryRing pieces={pieces} label={t("memory.ringLabel")}>
                <span className="text-4xl font-medium tabular-nums">
                  {usedShown == null ? "-" : `${formatNumber(Math.round(usedShown), locale)} %`}
                </span>
                <span className="mt-1 text-sm text-muted">{t("memory.ringUsed")}</span>
              </MemoryRing>
            ) : (
              <UnavailableNote title={t("memory.ringLabel")} reason={t("memory.ringWhy")} />
            )}
            <div>
              <ul>
                {pieces.map((p) => (
                  <li key={p.key}>
                    <Row label={p.label} value={fmt(p.bytes, locale)} />
                  </li>
                ))}
              </ul>
              {detail.reasons.length > 0 && (
                <ul className="mt-4 flex flex-col gap-1 border-l-2 border-text pl-4 text-sm">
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
            </div>
          </div>

          <Section title={t("memory.commit")}>
            <p className="text-lg font-medium">
              {fmt(detail.commitTotalBytes, locale)} / {fmt(detail.commitLimitBytes, locale)}
              {commitPct != null && (
                <span className="ml-2 text-sm text-muted">
                  ({formatNumber(commitPct, locale)} %)
                </span>
              )}
            </p>
            <div
              className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-border"
              role="progressbar"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={commitPct ?? 0}
              aria-label={t("memory.commit")}
            >
              <div className="h-full bg-text" style={{ width: `${commitPct ?? 0}%` }} />
            </div>
            <p className="mt-3 max-w-2xl text-sm text-muted">
              {detail.commitPeakBytes == null
                ? t("memory.commitWhyNoPeak")
                : t("memory.commitWhy", { peak: fmt(detail.commitPeakBytes, locale) })}
            </p>
          </Section>

          <Section title={t("relief.title")}>
            <ReliefPanel candidates={relief} onDone={() => void reload.current()} />
          </Section>

          <Section title={t("trim.title")}>
            {!isLinux() && <TrimPanel onDone={() => void reload.current()} />}
          </Section>

          <Section title={t("memory.detailsTitle")}>
            <div className="grid gap-x-12 min-[900px]:grid-cols-2">
              <div>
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
              </div>
              <div>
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
                <Row
                  label={t("memory.paging")}
                  hint={
                    paging == null && detail.pagesInputPerSec.unavailableReason
                      ? detail.pagesInputPerSec.unavailableReason
                      : t("memory.pagingWhy")
                  }
                  value={
                    paging == null ? (
                      <span
                        className="text-muted"
                        title={detail.pagesInputPerSec.unavailableReason ?? undefined}
                      >
                        {t("cpu.unavailable")}
                      </span>
                    ) : (
                      `${formatNumber(paging, locale)} ${t("memory.pagesPerSecond")}`
                    )
                  }
                />
                <Row
                  label={t("memory.pagingPeak")}
                  hint={t("memory.pagingPeakWhy")}
                  value={
                    detail.pagesInputPeak == null
                      ? t("cpu.unavailable")
                      : `${formatNumber(detail.pagesInputPeak, locale)} ${t("memory.pagesPerSecond")}`
                  }
                />
              </div>
            </div>
          </Section>

          <Section title={t("memory.processes")}>
            {procs === null ? (
              <LoadingState title={t("cpu.waiting")} />
            ) : (
              <MemoryProcessTable
                procs={procs}
                locale={locale}
                focusConfig={focus?.config}
                onFocusConfig={(config) => setFocus((f) => (f ? { ...f, config } : f))}
                onEnd={(pid) => void askToEnd(pid)}
                onChanged={() => void reload.current()}
              />
            )}
          </Section>

          {endDialog}

          <Disclosure label={t("memory.explainTitle")}>
            <p className="max-w-2xl">{t("memory.explainUsed")}</p>
            <p className="mt-2 max-w-2xl">{t("memory.explainNoClean")}</p>
            <p className="mt-2 max-w-2xl">{t("memory.processesWhy")}</p>
            <p className="mt-2 max-w-2xl">{t("memory.growthRule")}</p>
          </Disclosure>

          <Disclosure label={t("dashboard.details")}>
            <p>{t("memory.rules")}</p>
            <p className="mt-2 font-mono text-xs">
              {t("memory.source", { source: detail.source })}
            </p>
          </Disclosure>
        </>
      )}
    </section>
  );
}

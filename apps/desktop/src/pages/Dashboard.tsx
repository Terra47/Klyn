import { Channel } from "@tauri-apps/api/core";
import { Link } from "@tanstack/react-router";
import { ArrowRight } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type ActivityDto,
  type Reading_Deserialize as Reading,
  type Snapshot_Deserialize as Snapshot,
} from "../bindings";
import { LineChart } from "../components/ui/LineChart";
import { MetricIndicator } from "../components/ui/MetricIndicator";
import { formatBytes, formatNumber, splitUptime, toCpuView } from "../format";
import { MODULES } from "../modules";

/** Pontos mantidos nos gráficos (1 por segundo com a janela visível). */
const HISTORY_POINTS = 120;

type History = {
  times: number[];
  cpu: Array<number | null>;
  memory: Array<number | null>;
  gpu: Array<number | null>;
};

const EMPTY_HISTORY: History = { times: [], cpu: [], memory: [], gpu: [] };

function push<T>(list: T[], item: T): T[] {
  const next = [...list, item];
  return next.length > HISTORY_POINTS ? next.slice(next.length - HISTORY_POINTS) : next;
}

/** Um indicador a partir de uma leitura; leitura sem valor vira "indisponível" com o motivo. */
function readingProps(r: Reading | undefined) {
  return {
    value: r?.value ?? null,
    reason: r?.unavailableReason ?? undefined,
  };
}

export function Dashboard() {
  const { t, i18n } = useTranslation();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [history, setHistory] = useState<History>(EMPTY_HISTORY);
  const [error, setError] = useState<string | null>(null);
  const [activity, setActivity] = useState<ActivityDto[] | null>(null);
  const [activityError, setActivityError] = useState<string | null>(null);

  // Transmissão de amostras vinda do núcleo Rust.
  useEffect(() => {
    const channel = new Channel<Snapshot>();
    channel.onmessage = (next) => {
      setSnapshot(next);
      const at = (next.timestampMs ?? Date.now()) / 1000;
      setHistory((h) => ({
        times: push(h.times, at),
        cpu: push(h.cpu, next.cpu.value ?? null),
        memory: push(h.memory, next.memory.usedPercent.value ?? null),
        // A GPU é lida a cada ~3 s; entre leituras repete-se a última (rótulo informa isso).
        gpu: push(h.gpu, next.gpu?.utilization.value ?? null),
      }));
    };
    void commands.streamSnapshot(channel).then((result) => {
      if (result.status === "error") setError(result.error);
    });
    // O canal é fechado pelo Rust quando a janela some; nada a cancelar aqui.
  }, []);

  // Reduz a amostragem quando a janela não está visível.
  useEffect(() => {
    const report = () => void commands.setWindowVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", report);
    return () => document.removeEventListener("visibilitychange", report);
  }, []);

  useEffect(() => {
    let alive = true;
    const load = async () => {
      const result = await commands.recentActivity(8);
      if (!alive) return;
      if (result.status === "ok") {
        setActivity(result.data);
        setActivityError(null);
      } else {
        setActivityError(result.error);
      }
    };
    void load();
    const timer = window.setInterval(() => void load(), 30_000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);

  const locale = i18n.language;
  const cpuView = snapshot ? toCpuView(snapshot.cpu, locale) : null;
  const waiting = t("cpu.waiting");
  const dash = "—";
  const common = { sourceLabel: t("cpu.source"), unavailableText: t("cpu.unavailable"), locale };
  const mem = snapshot?.memory;
  const memRead = readingProps(mem?.usedPercent);
  const gpuRead = readingProps(snapshot?.gpu?.utilization);
  const uptimeRead = readingProps(snapshot?.uptimeSeconds);
  const up = uptimeRead.value === null ? null : splitUptime(uptimeRead.value);
  const seconds = Math.max(history.times.length, 1);

  return (
    <div className="flex flex-col gap-8">
      <header>
        <h1 className="text-3xl font-semibold tracking-tight">{t("dashboard.welcome")}</h1>
        <p className="mt-1 text-muted">{t("dashboard.subtitle")}</p>
      </header>

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {error ? (
          <MetricIndicator
            {...common}
            label={t("cpu.title")}
            value={null}
            unit=""
            window=""
            source={dash}
            unavailableText={t("cpu.error")}
            unavailableReason={error}
          />
        ) : cpuView === null ? (
          <MetricIndicator
            {...common}
            label={t("cpu.title")}
            value={null}
            unit=""
            window=""
            source={dash}
            unavailableText={waiting}
          />
        ) : (
          <MetricIndicator
            {...common}
            label={t("cpu.title")}
            value={cpuView.kind === "value" ? Number(snapshot?.cpu.value) : null}
            unit={cpuView.kind === "value" ? cpuView.unit : ""}
            window={
              cpuView.kind === "value"
                ? t("cpu.window", { seconds: formatNumber(cpuView.windowMs / 1000, locale) })
                : ""
            }
            source={cpuView.source}
            unavailableReason={cpuView.kind === "unavailable" ? cpuView.reason : undefined}
          />
        )}
        <MetricIndicator
          {...common}
          label={t("dashboard.memory")}
          value={memRead.value}
          unit="%"
          window={
            mem?.usedBytes != null && mem.totalBytes != null
              ? t("dashboard.memoryDetail", {
                  used: formatBytes(mem.usedBytes, locale),
                  total: formatBytes(mem.totalBytes, locale),
                })
              : ""
          }
          source={mem?.source ?? dash}
          unavailableText={snapshot ? t("cpu.unavailable") : waiting}
          unavailableReason={memRead.reason}
        />
        <MetricIndicator
          {...common}
          label={t("dashboard.gpu")}
          value={gpuRead.value}
          unit="%"
          window={t("dashboard.gpuWindow")}
          source={snapshot?.gpu?.source ?? dash}
          unavailableText={snapshot?.gpu ? t("cpu.unavailable") : waiting}
          unavailableReason={gpuRead.reason}
        />
        <section aria-live="off" className="rounded-lg border border-border bg-surface p-5">
          <h2 className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("dashboard.uptime")}
          </h2>
          {up === null ? (
            <p className="mt-3 text-lg font-medium">{snapshot ? t("cpu.unavailable") : waiting}</p>
          ) : (
            <p className="mt-3 text-3xl font-semibold tabular-nums">
              {t("dashboard.uptimeValue", up)}
            </p>
          )}
          <p className="mt-1 text-xs text-muted">
            {uptimeRead.reason ? `${uptimeRead.reason} · ` : ""}
            {t("cpu.source")}: {t("dashboard.uptimeSource")}
          </p>
        </section>
        <section aria-live="off" className="rounded-lg border border-border bg-surface p-5">
          <h2 className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("dashboard.temperature")}
          </h2>
          <p className="mt-3 text-lg font-medium">{t("cpu.unavailable")}</p>
          <p className="mt-1 text-xs text-muted">{t("dashboard.temperatureWhy")}</p>
        </section>
      </div>

      <section aria-labelledby="achados" className="flex flex-col gap-3">
        <h2 id="achados" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("findings.title")}
        </h2>
        {(snapshot?.findings ?? []).length === 0 ? (
          <p className="rounded-lg border border-border bg-surface p-4 text-sm text-muted">
            {snapshot ? t("findings.none") : t("cpu.waiting")}
            <span className="mt-1 block text-xs">{t("findings.rules")}</span>
          </p>
        ) : (
          <ul className="flex flex-col gap-3">
            {(snapshot?.findings ?? []).map((f) => {
              const path = MODULES.find((m) => m.id === f.module)?.path ?? "/";
              return (
                <li
                  key={`${f.kind}:${f.subject ?? ""}`}
                  className="flex items-start justify-between gap-4 rounded-lg border border-border bg-surface p-4"
                >
                  <div className="min-w-0">
                    <p className="font-medium">
                      {t(`findings.${f.kind}`, { subject: f.subject ?? "" })}
                    </p>
                    <p className="mt-1 text-xs text-muted">
                      {t("findings.rule", {
                        value: formatNumber(f.value ?? 0, locale),
                        threshold: formatNumber(f.threshold ?? 0, locale),
                      })}
                      {f.sustainedSeconds != null
                        ? ` ${t("findings.sustained", { minutes: Math.floor(f.sustainedSeconds / 60) })}`
                        : ""}
                    </p>
                  </div>
                  <Link
                    to={path}
                    className="shrink-0 text-sm underline underline-offset-4 hover:text-text"
                  >
                    {t("findings.investigate")}
                  </Link>
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <section aria-labelledby="atividade" className="flex flex-col gap-3">
        <h2 id="atividade" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("activity.title")}
        </h2>
        {activityError ? (
          <p className="rounded-lg border border-border bg-surface p-4 text-sm text-muted">
            {t("activity.unavailable", { reason: activityError })}
          </p>
        ) : activity === null ? (
          <p className="rounded-lg border border-border bg-surface p-4 text-sm text-muted">
            {t("cpu.waiting")}
          </p>
        ) : activity.length === 0 ? (
          <p className="rounded-lg border border-border bg-surface p-4 text-sm text-muted">
            {t("activity.none")}
          </p>
        ) : (
          <ul className="flex flex-col divide-y divide-border rounded-lg border border-border bg-surface">
            {activity.map((a, i) => (
              <li
                key={`${a.recordedAtMs}:${i}`}
                className="flex items-start justify-between gap-4 p-4"
              >
                <div className="min-w-0">
                  <p className="font-medium">
                    {t(`activity.op.${a.operation}`, { defaultValue: a.operation })}: {a.target}
                  </p>
                  <p className="mt-1 text-xs text-muted">
                    {a.recordedAtMs == null ? "—" : new Date(a.recordedAtMs).toLocaleString(locale)}
                    {a.failure ? ` · ${a.failure}` : ""}
                  </p>
                </div>
                <span className="shrink-0 text-sm text-muted">
                  {t(`activity.status.${a.status}`)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <section className="rounded-lg border border-border bg-surface p-5">
          <h2 className="mb-2 text-xs font-medium uppercase tracking-widest text-muted">
            {t("dashboard.chartsCpu", { seconds })}
          </h2>
          <LineChart
            label={t("dashboard.chartsCpu", { seconds })}
            times={history.times}
            values={history.cpu}
            unit="%"
            yRange={[0, 100]}
            height={160}
          />
        </section>
        <section className="rounded-lg border border-border bg-surface p-5">
          <h2 className="mb-2 text-xs font-medium uppercase tracking-widest text-muted">
            {t("dashboard.chartsMemory", { seconds })}
          </h2>
          <LineChart
            label={t("dashboard.chartsMemory", { seconds })}
            times={history.times}
            values={history.memory}
            unit="%"
            yRange={[0, 100]}
            height={160}
          />
        </section>
        <section className="rounded-lg border border-border bg-surface p-5">
          <h2 className="mb-2 text-xs font-medium uppercase tracking-widest text-muted">
            {t("dashboard.chartsGpu", { seconds })}
          </h2>
          <LineChart
            label={t("dashboard.chartsGpu", { seconds })}
            times={history.times}
            values={history.gpu}
            unit="%"
            yRange={[0, 100]}
            height={160}
          />
          <p className="mt-2 text-xs text-muted">{t("dashboard.gpuWindow")}</p>
        </section>
      </div>

      <section aria-labelledby="discos" className="flex flex-col gap-3">
        <h2 id="discos" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("dashboard.disks")}
        </h2>
        {snapshot?.volumesUnavailableReason ? (
          <p className="text-sm text-muted">
            {t("dashboard.unavailableDisks")} · {snapshot.volumesUnavailableReason}
          </p>
        ) : (
          <ul className="grid grid-cols-1 gap-3 lg:grid-cols-2">
            {(snapshot?.volumes ?? []).map((v) => {
              const { totalBytes, freeBytes, usedPercent } = v;
              const title = `${v.mount}${v.label ? ` · ${v.label}` : ""}${
                v.isSystem ? ` (${t("dashboard.system")})` : ""
              }`;
              // Valor não finito chega como null: mostramos a falta, nunca um zero inventado.
              if (totalBytes == null || freeBytes == null || usedPercent == null) {
                return (
                  <li key={v.mount} className="rounded-lg border border-border bg-surface p-4">
                    <span className="font-medium">{title}</span>
                    <p className="mt-2 text-xs text-muted">{t("cpu.unavailable")}</p>
                  </li>
                );
              }
              return (
                <li key={v.mount} className="rounded-lg border border-border bg-surface p-4">
                  <div className="flex items-baseline justify-between gap-3">
                    <span className="font-medium">{title}</span>
                    <span className="text-sm tabular-nums text-muted">
                      {formatNumber(usedPercent, locale)} %
                    </span>
                  </div>
                  <div
                    role="img"
                    aria-label={`${v.mount} ${formatNumber(usedPercent, locale)} %`}
                    className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-surface-2"
                  >
                    <div
                      className="h-full bg-accent"
                      style={{ width: `${Math.min(100, Math.max(0, usedPercent))}%` }}
                    />
                  </div>
                  <p className="mt-2 text-xs text-muted">
                    {t("dashboard.diskUsage", {
                      free: formatBytes(freeBytes, locale),
                      total: formatBytes(totalBytes, locale),
                    })}
                  </p>
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <section aria-labelledby="atalhos" className="flex flex-col gap-3">
        <h2 id="atalhos" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("dashboard.shortcuts")}
        </h2>
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
          {MODULES.filter((m) => m.id !== "dashboard").map(({ id, path, icon: Icon }) => (
            <Link
              key={id}
              to={path}
              className="group flex items-center gap-4 rounded-lg border border-border bg-surface p-4 transition-colors hover:bg-surface-2"
            >
              <span className="flex h-11 w-11 shrink-0 items-center justify-center rounded-md bg-accent text-accent-fg">
                <Icon size={20} aria-hidden />
              </span>
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="font-medium">{t(`modules.${id}.name`)}</span>
                <span className="truncate text-sm text-muted">
                  {t(`modules.${id}.description`)}
                </span>
              </span>
              <ArrowRight
                aria-hidden
                size={16}
                className="text-muted transition-transform group-hover:translate-x-0.5"
              />
            </Link>
          ))}
        </div>
      </section>
    </div>
  );
}

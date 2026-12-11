import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ActivityDto } from "../bindings";
import { Disc } from "../components/Disc";
import { Disclosure, Row, Section } from "../components/ui/Page";
import { TemperaturePanel } from "./TemperaturePanel";
import { ErrorState, LoadingState } from "../components/ui/states";
import { formatBytes, formatNumber, splitUptime } from "../format";
import { useIntroActive } from "../lib/introState";
import { quadrantValues, useSnapshot } from "../lib/snapshot";
import { useLiveSeconds } from "../lib/liveSeconds";
import { MODULES } from "../modules";
import { ATTENTION_ACTION, ATTENTION_AT, attentionOf } from "../lib/attention";
import { groupActivity } from "../lib/activityGroups";
import { Button } from "../components/ui/Button";
import { FocusControl } from "../components/FocusControl";
import { RestoreDialog } from "./RestoreDialog";

function useRecentActivity() {
  const [activity, setActivity] = useState<ActivityDto[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    const load = async () => {
      const result = await commands.recentActivity(8);
      if (!alive) return;
      if (result.status === "ok") {
        setActivity(result.data);
        setError(null);
      } else {
        setError(result.error);
      }
    };
    void load();
    const timer = window.setInterval(() => {
      if (document.visibilityState === "visible") void load();
    }, 30_000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);
  return { activity, error };
}

/** Só limpezas concluídas (itens movidos para a quarentena) têm o que restaurar. */
const canRestore = (g: { operation: string; status: string }) =>
  g.operation === "delete_path" && g.status === "succeeded";

export function Dashboard() {
  const { t, i18n } = useTranslation();
  const { snapshot, error } = useSnapshot();
  const introActive = useIntroActive();
  const { activity, error: activityError } = useRecentActivity();
  const locale = i18n.language;
  const values = quadrantValues(snapshot);
  const findings = snapshot?.findings ?? [];
  const attention = attentionOf(values);
  const [restorePaths, setRestorePaths] = useState<string[] | null>(null);

  const status = error
    ? t("dashboard.statusError")
    : !snapshot
      ? t("dashboard.statusReading")
      : findings.length > 0 || attention.length > 0
        ? t("dashboard.statusAttention")
        : t("dashboard.statusOk");
  const lead = error
    ? error
    : !snapshot
      ? t("dashboard.leadReading")
      : findings.length === 0 && attention.length === 0
        ? t("dashboard.leadOk")
        : undefined;

  const mem = snapshot?.memory;
  const upSeconds = useLiveSeconds(snapshot?.uptimeSeconds.value ?? null);
  const up = upSeconds === null ? null : splitUptime(upSeconds);
  const systemVolume = snapshot?.volumes.find((v) => v.isSystem);

  return (
    <div className="flex flex-col gap-12">
      <div className="grid items-center gap-10 min-[1080px]:grid-cols-[minmax(0,1fr)_minmax(0,26rem)] min-[1080px]:gap-16">
        <Disc values={values} hidden={introActive} />
        <div>
          <h1 className="text-4xl font-medium tracking-tight">{status}</h1>
          {lead && <p className="mt-3 leading-relaxed text-muted">{lead}</p>}
          {snapshot && !error && (
            <div className="mt-5 flex flex-wrap gap-3">
              <Link to={ATTENTION_ACTION.disk.to} hash="limpeza">
                <Button variant="secondary" tabIndex={-1}>
                  {t("dashboard.quick.clean")}
                </Button>
              </Link>
              <Link to={ATTENTION_ACTION.memory.to}>
                <Button variant="secondary" tabIndex={-1}>
                  {t("dashboard.quick.memory")}
                </Button>
              </Link>
              <Link to={ATTENTION_ACTION.cpu.to}>
                <Button variant="secondary" tabIndex={-1}>
                  {t("dashboard.quick.processes")}
                </Button>
              </Link>
              <FocusControl />
            </div>
          )}
          {attention.length > 0 && (
            <ul className="mt-6 border-t border-border">
              {attention.map((id) => {
                const action = ATTENTION_ACTION[id];
                return (
                  <li key={id}>
                    <Row
                      label={t(`dashboard.attention.${id}`, {
                        value: formatNumber(values[id] ?? 0, locale),
                      })}
                      hint={t("dashboard.attention.rule", { limit: ATTENTION_AT })}
                      action={
                        <Link
                          to={action.to}
                          hash={action.hash}
                          className="text-sm underline underline-offset-4 hover:text-text"
                        >
                          {t(`dashboard.attention.suggest.${id}`)}
                        </Link>
                      }
                    />
                  </li>
                );
              })}
            </ul>
          )}
          {error ? (
            <div className="mt-6">
              <ErrorState title={t("dashboard.statusError")} detail={error} />
            </div>
          ) : !snapshot ? (
            <div className="mt-6">
              <LoadingState title={t("dashboard.statusReading")} />
            </div>
          ) : (
            <div className="mt-8 flex flex-col">
              <div className="border-t border-border">
                <Row
                  label={t("dashboard.uptime")}
                  value={up === null ? "-" : t("dashboard.uptimeValue", up)}
                />
                {mem?.usedBytes != null && mem.totalBytes != null && (
                  <Row
                    label={t("dashboard.memory")}
                    value={t("dashboard.memoryDetail", {
                      used: formatBytes(mem.usedBytes, locale),
                      total: formatBytes(mem.totalBytes, locale),
                    })}
                  />
                )}
                {systemVolume?.freeBytes != null && systemVolume.totalBytes != null && (
                  <Row
                    label={t("dashboard.systemDisk")}
                    value={t("dashboard.diskUsage", {
                      free: formatBytes(systemVolume.freeBytes, locale),
                      total: formatBytes(systemVolume.totalBytes, locale),
                    })}
                  />
                )}
              </div>
              <div className="mt-6">
                <TemperaturePanel />
              </div>
            </div>
          )}
        </div>
      </div>

      {findings.length > 0 && (
        <Section title={t("findings.title")}>
          <ul>
            {findings.map((f) => {
              const path = MODULES.find((m) => m.id === f.module)?.path ?? "/";
              return (
                <li key={`${f.kind}:${f.subject ?? ""}`}>
                  <Row
                    label={t(`findings.${f.kind}`, { subject: f.subject ?? "" })}
                    hint={
                      <>
                        {t("findings.rule", {
                          value: formatNumber(f.value ?? 0, locale),
                          threshold: formatNumber(f.threshold ?? 0, locale),
                        })}
                        {f.sustainedSeconds != null
                          ? ` ${t("findings.sustained", { minutes: Math.floor(f.sustainedSeconds / 60) })}`
                          : ""}
                      </>
                    }
                    action={
                      <Link
                        to={path}
                        className="text-sm underline underline-offset-4 hover:text-text"
                      >
                        {t("findings.investigate")}
                      </Link>
                    }
                  />
                </li>
              );
            })}
          </ul>
        </Section>
      )}

      <Section title={t("activity.title")}>
        {activityError ? (
          <ErrorState title={t("activity.unavailable", { reason: activityError })} />
        ) : activity === null ? (
          <LoadingState title={t("cpu.waiting")} />
        ) : activity.length === 0 ? (
          <p className="text-sm text-muted">{t("activity.none")}</p>
        ) : (
          <ul>
            {groupActivity(activity).map((g) =>
              g.items.length === 1 ? (
                <li key={g.key}>
                  <Row
                    label={`${t(`activity.op.${g.operation}`, { defaultValue: g.operation })}: ${g.items[0]?.target ?? ""}`}
                    hint={`${g.atMs == null ? "-" : new Date(g.atMs).toLocaleString(locale)}${g.items[0]?.failure ? ` · ${g.items[0].failure}` : ""}`}
                    action={
                      <>
                        {canRestore(g) && (
                          <Button
                            variant="ghost"
                            className="px-2 py-1 text-xs"
                            onClick={() => setRestorePaths(g.items.map((i) => i.target))}
                          >
                            {t("restore.open")}
                          </Button>
                        )}
                        <span className="text-sm text-muted">
                          {t(`activity.status.${g.status}`)}
                        </span>
                      </>
                    }
                  />
                </li>
              ) : (
                <li key={g.key}>
                  <Row
                    label={t("activity.batch", {
                      op: t(`activity.op.${g.operation}`, { defaultValue: g.operation }),
                      count: g.items.length,
                    })}
                    hint={g.atMs == null ? "-" : new Date(g.atMs).toLocaleString(locale)}
                    action={
                      <>
                        {canRestore(g) && (
                          <Button
                            variant="ghost"
                            className="px-2 py-1 text-xs"
                            onClick={() => setRestorePaths(g.items.map((i) => i.target))}
                          >
                            {t("restore.open")}
                          </Button>
                        )}
                        <span className="text-sm text-muted">
                          {t(`activity.status.${g.status}`)}
                        </span>
                      </>
                    }
                  />
                  <Disclosure label={t("activity.showPaths", { count: g.items.length })}>
                    <ul className="selectable flex flex-col gap-1 font-mono text-xs">
                      {g.items.map((a, i) => (
                        <li key={`${a.target}:${i}`} className="truncate" title={a.target}>
                          {a.target}
                        </li>
                      ))}
                    </ul>
                  </Disclosure>
                </li>
              ),
            )}
          </ul>
        )}
      </Section>

      <RestoreDialog
        open={restorePaths !== null}
        onClose={() => setRestorePaths(null)}
        paths={restorePaths ?? []}
      />

      <Disclosure label={t("dashboard.details")}>
        <p className="mb-3">{t("dashboard.detailsHelp")}</p>
        <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2">
          <dt>{t("cpu.title")}</dt>
          <dd className="selectable font-mono text-xs">
            {snapshot
              ? `${snapshot.cpu.source}${snapshot.cpu.unavailableReason ? ` · ${snapshot.cpu.unavailableReason}` : ""}`
              : "-"}
          </dd>
          <dt>{t("dashboard.memory")}</dt>
          <dd className="selectable font-mono text-xs">
            {mem
              ? `${mem.source}${mem.usedPercent.unavailableReason ? ` · ${mem.usedPercent.unavailableReason}` : ""}`
              : "-"}
          </dd>
          <dt>{t("dashboard.gpu")}</dt>
          <dd className="selectable font-mono text-xs">
            {snapshot?.gpu
              ? `${snapshot.gpu.source}${snapshot.gpu.utilization.unavailableReason ? ` · ${snapshot.gpu.utilization.unavailableReason}` : ""}`
              : "-"}
          </dd>
          <dt>{t("dashboard.uptime")}</dt>
          <dd className="selectable font-mono text-xs">{t("dashboard.uptimeSource")}</dd>
        </dl>
      </Disclosure>
    </div>
  );
}

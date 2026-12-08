import type { ActivityDto, Snapshot } from "../bindings";
import { formatBytes } from "../format";

type T = (key: string, opts?: Record<string, unknown>) => string;

export type SummaryInput = {
  snapshot: Snapshot | null;
  activity: ActivityDto[] | null;
  nowMs: number;
  locale: string;
};

const WEEK = 7 * 86_400_000;

/** "3 d 4 h", "5 h 12 min" ou "8 min", a partir de segundos. */
export function formatUptime(seconds: number, t: T): string {
  const d = Math.floor(seconds / 86_400);
  const h = Math.floor((seconds % 86_400) / 3_600);
  const m = Math.floor((seconds % 3_600) / 60);
  if (d > 0) return t("report.uptimeDays", { d, h });
  if (h > 0) return t("report.uptimeHours", { h, m });
  return t("report.uptimeMinutes", { m });
}

/**
 * Retrato rápido do estado atual: espaço livre, tempo ligado, memória, achados do Klyn e ações
 * recentes. Só usa o que o app já leu; o que não existe vira uma linha dizendo isso, nunca zero.
 */
export function buildSummary(input: SummaryInput, t: T): string[] {
  const { snapshot, activity, nowMs, locale } = input;
  const lines: string[] = [];
  if (!snapshot) {
    lines.push(`- ${t("report.summaryNoSnapshot")}`);
  } else {
    const up = snapshot.uptimeSeconds.value;
    lines.push(
      `- ${t("report.uptime")}: ${up == null ? "—" : formatUptime(up, t)}`,
      `- ${t("report.memoryUse")}: ${
        snapshot.memory.usedPercent.value == null
          ? "—"
          : `${snapshot.memory.usedPercent.value.toFixed(0)} %`
      }`,
    );
    for (const v of snapshot.volumes) {
      if (v.freeBytes == null || v.totalBytes == null) continue;
      lines.push(
        `- ${t("report.free", {
          mount: v.mount,
          free: formatBytes(v.freeBytes, locale),
          total: formatBytes(v.totalBytes, locale),
        })}`,
      );
    }
    lines.push(
      `- ${t("report.findings")}: ${
        snapshot.findings.length === 0
          ? t("report.findingsNone")
          : snapshot.findings
              .map((f) => t(`report.finding.${f.kind}`, { defaultValue: f.kind }))
              .join(", ")
      }`,
    );
  }
  if (activity) {
    const recent = activity.filter((a) => a.recordedAtMs != null && nowMs - a.recordedAtMs <= WEEK);
    const ok = recent.filter((a) => a.status === "succeeded").length;
    const failed = recent.filter((a) => a.status === "failed").length;
    lines.push(`- ${t("report.recent", { total: recent.length, ok, failed })}`);
  }
  return lines;
}

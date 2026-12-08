import { describe, expect, it } from "vitest";
import type { ActivityDto, Snapshot } from "../bindings";
import { buildSummary, formatUptime } from "./reportSummary";

const t = (k: string, o?: Record<string, unknown>) =>
  o ? `${k}${JSON.stringify(o).replace(/"/g, "")}` : k;

describe("formatUptime", () => {
  it("picks days, hours or minutes", () => {
    expect(formatUptime(3 * 86_400 + 4 * 3_600, t)).toContain("report.uptimeDays");
    expect(formatUptime(5 * 3_600 + 60, t)).toContain("report.uptimeHours");
    expect(formatUptime(480, t)).toContain("report.uptimeMinutes");
  });
});

describe("buildSummary", () => {
  const now = 10 * 86_400_000;
  const act = (ageDays: number, status: string): ActivityDto => ({
    recordedAtMs: now - ageDays * 86_400_000,
    operation: "x",
    target: "y",
    status,
    failure: null,
  });
  it("says so when there is no reading and never invents zeros", () => {
    const lines = buildSummary({ snapshot: null, activity: null, nowMs: now, locale: "pt-BR" }, t);
    expect(lines).toEqual(["- report.summaryNoSnapshot"]);
  });
  it("counts only the last 7 days of activity", () => {
    const lines = buildSummary(
      {
        snapshot: null,
        activity: [act(1, "succeeded"), act(2, "failed"), act(9, "succeeded")],
        nowMs: now,
        locale: "pt-BR",
      },
      t,
    );
    expect(lines.at(-1)).toContain("total:2");
    expect(lines.at(-1)).toContain("ok:1");
    expect(lines.at(-1)).toContain("failed:1");
  });
  it("skips volumes without sizes and reports findings", () => {
    const snap = {
      uptimeSeconds: { value: 600, unavailableReason: null },
      memory: { usedPercent: { value: 41.6, unavailableReason: null } },
      volumes: [
        { mount: "C:\\", freeBytes: 10, totalBytes: 100 },
        { mount: "D:\\", freeBytes: null, totalBytes: null },
      ],
      findings: [{ kind: "disk_full" }],
    } as unknown as Snapshot;
    const lines = buildSummary({ snapshot: snap, activity: null, nowMs: now, locale: "pt-BR" }, t);
    expect(lines.filter((l) => l.includes("report.free"))).toHaveLength(1);
    expect(lines.join("\n")).toContain("report.finding.disk_full");
  });
});

import { describe, expect, it } from "vitest";
import type { EventGroupDto, ProcessDto, Snapshot } from "../bindings";
import { attentionPoints } from "./bottleneck";

const snap = (mem: number, cpu: number, freePct: number) =>
  ({
    cpu: { value: cpu },
    memory: { usedPercent: { value: mem } },
    volumes: [{ mount: "C:\\", isSystem: true, totalBytes: 100, freeBytes: freePct }],
  }) as unknown as Snapshot;

const proc = (name: string, ws: number, cpu: number) =>
  ({ name, workingSetBytes: ws, cpuPercent: cpu }) as unknown as ProcessDto;

describe("attentionPoints", () => {
  it("returns nothing when no rule is reached", () => {
    expect(attentionPoints(snap(40, 10, 50), [], [])).toEqual([]);
  });
  it("orders disk, memory, cpu, events and names the heaviest process", () => {
    const ev = [{ critical: true, count: 2 }] as unknown as EventGroupDto[];
    const out = attentionPoints(snap(90, 85, 5), [proc("a", 10, 1), proc("b", 99, 50)], ev);
    expect(out.map((o) => o.key)).toEqual(["disk", "memory", "cpu", "events"]);
    expect(out[1]?.params.top).toBe("b");
    expect(out[3]?.params.count).toBe(2);
  });
  it("works without a snapshot and ignores non-critical events", () => {
    const ev = [{ critical: false, count: 9 }] as unknown as EventGroupDto[];
    expect(attentionPoints(null, null, ev)).toEqual([]);
  });
});

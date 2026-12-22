import { describe, expect, it } from "vitest";
import { AlertTracker, REMIND_MS, findingKey } from "./alerts";

const f = (kind: string, subject: string | null = null) => ({
  kind,
  subject,
  value: 95,
  threshold: 90,
  sustainedSeconds: null,
  module: "storage",
});

describe("AlertTracker", () => {
  it("avisa uma vez ao surgir e não repete enquanto o achado continua", () => {
    const t = new AlertTracker();
    expect(t.next([f("disk_full", "/")], 0)).toHaveLength(1);
    expect(t.next([f("disk_full", "/")], 60_000)).toHaveLength(0);
  });

  it("avisa de novo quando o achado some e volta", () => {
    const t = new AlertTracker();
    t.next([f("cpu_high")], 0);
    expect(t.next([], 1000)).toHaveLength(0);
    expect(t.next([f("cpu_high")], 2000)).toHaveLength(1);
  });

  it("lembra de novo só depois do intervalo", () => {
    const t = new AlertTracker();
    t.next([f("memory_high")], 0);
    expect(t.next([f("memory_high")], REMIND_MS - 1)).toHaveLength(0);
    expect(t.next([f("memory_high")], REMIND_MS)).toHaveLength(1);
  });

  it("trata volumes diferentes como achados diferentes", () => {
    const t = new AlertTracker();
    expect(t.next([f("disk_full", "/"), f("disk_full", "/home")], 0)).toHaveLength(2);
    expect(findingKey(f("disk_full", "/home"))).toBe("disk_full:/home");
  });
});

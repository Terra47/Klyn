import { describe, expect, it } from "vitest";
import type { EventGroupDto } from "../bindings";
import { filterEvents, sortEvents } from "./events";

const ev = (id: number, critical: boolean, count: number, lastTime: string): EventGroupDto => ({
  log: "System",
  provider: "P",
  eventId: id,
  critical,
  count,
  lastTime,
  hint: null,
});

describe("events", () => {
  const list = [
    ev(1, false, 50, "2026-12-01T00:00:00Z"),
    ev(2, true, 1, "2026-12-02T00:00:00Z"),
    ev(3, true, 5, "2026-12-01T00:00:00Z"),
    ev(4, false, 50, "2026-12-05T00:00:00Z"),
  ];
  it("puts critical first, then count, then the most recent", () => {
    expect(sortEvents(list).map((e) => e.eventId)).toEqual([3, 2, 4, 1]);
  });
  it("filters by level", () => {
    expect(filterEvents(list, "critical").map((e) => e.eventId)).toEqual([2, 3]);
    expect(filterEvents(list, "error").map((e) => e.eventId)).toEqual([1, 4]);
    expect(filterEvents(list, "all")).toHaveLength(4);
  });
});

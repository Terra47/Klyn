import { describe, expect, it } from "vitest";
import { groupFamilies, olderThan } from "./appFamilies";

const app = (name: string, publisher: string | null = "Microsoft Corporation") => ({
  name,
  publisher,
});

describe("groupFamilies", () => {
  it("groups three or more apps of the same publisher and first word", () => {
    const rows = groupFamilies([
      app("Firefox", "Mozilla"),
      app("Xbox Identity Provider"),
      app("Xbox TCUI"),
      app("Notepad"),
      app("XBOX"),
    ]);
    expect(rows.map((r) => (r.kind === "family" ? `f:${r.apps.length}` : r.app.name))).toEqual([
      "Firefox",
      "f:3",
      "Notepad",
    ]);
  });
  it("does not group pairs, generic words, or different publishers", () => {
    const rows = groupFamilies([
      app("Microsoft Edge"),
      app("Microsoft Teams"),
      app("Microsoft Store"),
      app("Xbox A", "One"),
      app("Xbox B", "Two"),
      app("Xbox C", "Three"),
    ]);
    expect(rows.every((r) => r.kind === "app")).toBe(true);
  });
});

describe("olderThan", () => {
  const now = 1_000 * 86_400_000;
  it("filters by installation date and drops apps without one", () => {
    expect(olderThan(now - 400 * 86_400_000, "365", now)).toBe(true);
    expect(olderThan(now - 100 * 86_400_000, "365", now)).toBe(false);
    expect(olderThan(null, "365", now)).toBe(false);
    expect(olderThan(null, "any", now)).toBe(true);
  });
});

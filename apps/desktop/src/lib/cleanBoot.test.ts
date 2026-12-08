import { describe, expect, it } from "vitest";
import { cleanBootCandidates, snapshot } from "./cleanBoot";

const base = {
  enabled: true,
  canToggle: true,
  needsAdmin: false,
  source: "run_user",
  publisher: "Acme",
  name: "A",
  impact: null,
};

describe("cleanBootCandidates", () => {
  it("keeps only enabled, user-level, non-Microsoft items that need no admin", () => {
    const list = [
      { ...base, name: "ok" },
      { ...base, name: "off", enabled: false },
      { ...base, name: "admin", needsAdmin: true },
      { ...base, name: "machine", source: "run_machine" },
      { ...base, name: "ms", publisher: "Microsoft Corporation" },
      { ...base, name: "locked", canToggle: false },
    ];
    expect(cleanBootCandidates(list).map((i) => i.name)).toEqual(["ok"]);
  });
  it("lists the heaviest first", () => {
    const list = [
      { ...base, name: "small", impact: { processes: 1, workingSetBytes: 10, cpuTimeMs: 0 } },
      { ...base, name: "big", impact: { processes: 1, workingSetBytes: 500, cpuTimeMs: 0 } },
      { ...base, name: "idle" },
    ];
    expect(cleanBootCandidates(list).map((i) => i.name)).toEqual(["big", "small", "idle"]);
  });
});

describe("snapshot", () => {
  it("counts running items and their memory", () => {
    expect(
      snapshot([
        { impact: { processes: 2, workingSetBytes: 100, cpuTimeMs: 0 } },
        { impact: null },
        { impact: { processes: 1, workingSetBytes: null, cpuTimeMs: null } },
      ]),
    ).toEqual({ running: 2, bytes: 100 });
  });
});

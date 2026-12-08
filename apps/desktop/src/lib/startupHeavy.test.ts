import { describe, expect, it } from "vitest";
import { isHeavy } from "./startupHeavy";

const MIB = 1024 * 1024;
describe("isHeavy", () => {
  it("flags memory or CPU above the limits, only for enabled running items", () => {
    expect(isHeavy({ enabled: true, impact: { workingSetBytes: 300 * MIB, cpuTimeMs: 0 } })).toBe(
      true,
    );
    expect(
      isHeavy({ enabled: true, impact: { workingSetBytes: 10 * MIB, cpuTimeMs: 31_000 } }),
    ).toBe(true);
    expect(
      isHeavy({ enabled: true, impact: { workingSetBytes: 10 * MIB, cpuTimeMs: 1_000 } }),
    ).toBe(false);
    expect(isHeavy({ enabled: false, impact: { workingSetBytes: 900 * MIB, cpuTimeMs: 0 } })).toBe(
      false,
    );
    expect(isHeavy({ enabled: true, impact: null })).toBe(false);
    expect(isHeavy({ enabled: true, impact: { workingSetBytes: null, cpuTimeMs: null } })).toBe(
      false,
    );
  });
});

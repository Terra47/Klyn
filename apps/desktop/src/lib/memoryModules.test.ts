import { describe, expect, it } from "vitest";
import { memoryBelowRated, memorySpeed } from "./memoryModules";

const t = (k: string, o?: Record<string, unknown>) => `${k}:${o?.now}/${o?.rated}`;

describe("memory modules", () => {
  it("flags a module running below its rated speed", () => {
    expect(memoryBelowRated({ speedMhz: 3600, configuredMhz: 2133 })).toBe(true);
    expect(memoryBelowRated({ speedMhz: 3600, configuredMhz: 3600 })).toBe(false);
    expect(memoryBelowRated({ speedMhz: 3600, configuredMhz: null })).toBe(false);
  });
  it("formats the speed without inventing values", () => {
    expect(memorySpeed({ speedMhz: 3600, configuredMhz: 3600 }, t)).toBe("3600 MHz");
    expect(memorySpeed({ speedMhz: 3600, configuredMhz: 2133 }, t)).toBe(
      "hardware.runningBelow:2133/3600",
    );
    expect(memorySpeed({ speedMhz: null, configuredMhz: null }, t)).toBeNull();
  });
});

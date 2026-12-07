import { describe, expect, it } from "vitest";
import { NO_VALUES, quadrantValues, readingsReady } from "./snapshot";
import type { Snapshot } from "../bindings";

const snap = (over: Record<string, unknown> = {}) =>
  ({
    cpu: { value: 30 },
    memory: { usedPercent: { value: 55 } },
    gpu: { utilization: { value: 10 } },
    volumes: [
      { isSystem: false, usedPercent: 5 },
      { isSystem: true, usedPercent: 70 },
    ],
    ...over,
  }) as unknown as Snapshot;

describe("snapshot", () => {
  it("sem snapshot não há valores", () => expect(quadrantValues(null)).toEqual(NO_VALUES));
  it("extrai os quatro quadrantes", () =>
    expect(quadrantValues(snap())).toEqual({ cpu: 30, memory: 55, gpu: 10, disk: 70 }));
  it("sem GPU fica nulo, sem inventar", () =>
    expect(quadrantValues(snap({ gpu: null })).gpu).toBeNull());
  it("espera a GPU só quando pedido", () => {
    expect(readingsReady(snap({ gpu: null }), false)).toBe(true);
    expect(readingsReady(snap({ gpu: null }), true)).toBe(false);
    expect(readingsReady(null, false)).toBe(false);
  });
});

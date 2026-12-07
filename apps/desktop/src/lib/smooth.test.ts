import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SMOOTH_MS, useSmoothedValues } from "./smooth";

describe("useSmoothedValues", () => {
  beforeEach(() =>
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance"] }),
  );
  afterEach(() => vi.useRealTimers());

  it("começa no valor inicial, sem animar", () => {
    const { result } = renderHook(() => useSmoothedValues([30, null]));
    expect(result.current).toEqual([30, null]);
  });

  it("passa por valores intermediários e chega ao novo valor", async () => {
    const { result, rerender } = renderHook(({ v }) => useSmoothedValues(v), {
      initialProps: { v: [20] as Array<number | null> },
    });
    rerender({ v: [80] });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SMOOTH_MS / 2);
    });
    const mid = result.current[0] as number;
    expect(mid).toBeGreaterThan(20);
    expect(mid).toBeLessThan(80);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(SMOOTH_MS);
    });
    expect(result.current[0]).toBe(80);
  });

  it("sem leitura aparece na hora, nunca interpolado", async () => {
    const { result, rerender } = renderHook(({ v }) => useSmoothedValues(v), {
      initialProps: { v: [50] as Array<number | null> },
    });
    rerender({ v: [null] });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(result.current[0]).toBeNull();
  });
});

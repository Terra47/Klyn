import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

function motion(reduce: boolean) {
  window.matchMedia = ((q: string) => ({
    matches: reduce && q.includes("reduce"),
    media: q,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia;
}

/** Carrega o módulo do zero: o estado "intro ativa" é decidido na primeira leitura. */
async function load() {
  vi.resetModules();
  const { Intro } = await import("./Intro");
  const state = await import("../lib/introState");
  return { Intro, state };
}

describe("Intro", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance"] });
  });
  afterEach(() => vi.useRealTimers());

  it("sem escolha e sem reduzir movimento: cobre a tela e depois termina sozinha", async () => {
    motion(false);
    const { Intro, state } = await load();
    expect(state.isIntroActive()).toBe(true);
    const { container } = render(<Intro />);
    expect(container.firstChild).not.toBeNull();
    // Sem leituras, a intro espera o limite e termina mesmo assim (nunca fica presa).
    await act(async () => {
      await vi.advanceTimersByTimeAsync(15000);
    });
    expect(state.isIntroActive()).toBe(false);
    expect(container.firstChild).toBeNull();
  });

  it("com Desligada escolhida, não cobre a tela", async () => {
    motion(false);
    localStorage.setItem("klyn.intro", "off");
    const { Intro, state } = await load();
    expect(state.isIntroActive()).toBe(false);
    const { container } = render(<Intro />);
    expect(container.firstChild).toBeNull();
    expect(screen.queryByText("KLYN")).toBeNull();
  });
});

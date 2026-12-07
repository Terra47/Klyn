import { beforeEach, describe, expect, it } from "vitest";
import { effectiveIntroMode, savedIntroMode, setIntroMode } from "./introSetting";

function mockMotion(reduce: boolean) {
  window.matchMedia = ((q: string) => ({
    matches: reduce && q.includes("reduce"),
    media: q,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia;
}

describe("introSetting", () => {
  beforeEach(() => {
    localStorage.clear();
    mockMotion(false);
  });
  it("padrão é completa", () => expect(savedIntroMode()).toBe("full"));
  it("guarda a escolha", () => {
    setIntroMode("short");
    expect(savedIntroMode()).toBe("short");
  });
  it("ignora valor inválido", () => {
    localStorage.setItem("klyn.intro", "xyz");
    expect(savedIntroMode()).toBe("full");
  });
  it("reduzir movimento desliga a intro", () => {
    setIntroMode("full");
    mockMotion(true);
    expect(effectiveIntroMode()).toBe("off");
  });
});

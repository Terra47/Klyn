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
  it("sem escolha, a intro roda completa mesmo com animações do Windows desligadas", () => {
    mockMotion(true);
    expect(effectiveIntroMode()).toBe("full");
  });
  it("escolha explícita vale sempre", () => {
    mockMotion(true);
    setIntroMode("off");
    expect(effectiveIntroMode()).toBe("off");
    setIntroMode("short");
    expect(effectiveIntroMode()).toBe("short");
  });
});

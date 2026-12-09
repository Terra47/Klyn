import { describe, expect, it } from "vitest";
import { primaryAction, type UpdateStatus } from "./state";

const base: UpdateStatus = {
  installed: "0.10.0",
  latest: "0.10.0",
  updateAvailable: false,
  launcherSupported: true,
  news: [],
};

describe("primaryAction", () => {
  it("instala quando nada está instalado", () => {
    expect(
      primaryAction({ ...base, installed: null, updateAvailable: true }),
    ).toBe("install");
  });
  it("atualiza quando há versão nova", () => {
    expect(primaryAction({ ...base, updateAvailable: true })).toBe("update");
  });
  it("abre quando está em dia", () => {
    expect(primaryAction(base)).toBe("launch");
  });
  it("pede para atualizar o launcher antes de tudo", () => {
    expect(
      primaryAction({
        ...base,
        launcherSupported: false,
        updateAvailable: true,
      }),
    ).toBe("launcher-outdated");
  });
});

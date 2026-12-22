import { describe, expect, it } from "vitest";
import {
  actionLabel,
  failureText,
  formatDate,
  formatEta,
  formatMb,
  platformName,
  primaryAction,
  speedOf,
  toCmdError,
  type UpdateStatus,
} from "./state";

const base: UpdateStatus = {
  installed: "0.10.0",
  latest: "0.10.0",
  updateAvailable: false,
  launcherSupported: true,
  platform: "windows-x86_64",
  platformNotice: null,
  packageBytes: 65_000_000,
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
  it("avisa quando não há build para a plataforma e nada está instalado", () => {
    expect(
      primaryAction({
        ...base,
        installed: null,
        platformNotice: "ainda não há Klyn para freebsd x86_64",
      }),
    ).toBe("no-build");
  });
  it("mantém abrir quando há instalação mas não há build novo", () => {
    expect(
      primaryAction({
        ...base,
        platformNotice: "sem build",
        updateAvailable: false,
      }),
    ).toBe("launch");
  });
  it("launcher desatualizado vence tudo", () => {
    expect(
      primaryAction({
        ...base,
        launcherSupported: false,
        updateAvailable: true,
      }),
    ).toBe("launcher-outdated");
  });
});

describe("textos", () => {
  it("o botão traz a versão nova", () => {
    expect(actionLabel("update", { ...base, latest: "0.12.0" })).toBe(
      "Atualizar para 0.12.0",
    );
    expect(actionLabel("launch", base)).toBe("Iniciar Klyn");
  });
  it("nomes de plataforma", () => {
    expect(platformName("windows-x86_64")).toBe("Windows x64");
    expect(platformName("linux-x86_64")).toBe("Linux x64");
    expect(platformName("freebsd-x86_64")).toBe("freebsd-x86_64");
  });
  it("datas em português", () => {
    expect(formatDate("2026-12-09")).toBe("9 de dezembro");
    expect(formatDate("amanhã")).toBe("amanhã");
  });
  it("tamanho em MB com vírgula", () => {
    expect(formatMb(65_431_000)).toBe("62,4 MB");
  });
  it("tempo restante", () => {
    expect(formatEta(10_000_000, 0)).toBeNull();
    expect(formatEta(10_000_000, 5_000_000)).toBe("faltam 2 s");
    expect(formatEta(500_000_000, 5_000_000)).toBe("faltam 1 min 40 s");
  });
  it("velocidade pela janela de amostras", () => {
    expect(speedOf([])).toBe(0);
    expect(
      speedOf([
        { t: 0, bytes: 0 },
        { t: 2000, bytes: 4_000_000 },
      ]),
    ).toBe(2_000_000);
  });
  it("falha de hash tem texto próprio e sem travessões", () => {
    const t = failureText({ kind: "hash", message: "x" });
    expect(t).toContain("SHA-256");
    expect(t.includes(String.fromCharCode(0x2014))).toBe(false);
    expect(t.includes(String.fromCharCode(0x2013))).toBe(false);
  });
  it("Klyn aberto tem texto próprio e sem travessões", () => {
    const t = failureText({ kind: "in-use", message: "x" });
    expect(t).toContain("bandeja");
    expect(t.includes(String.fromCharCode(0x2014))).toBe(false);
    expect(t.includes(String.fromCharCode(0x2013))).toBe(false);
  });
  it("aceita erro em texto puro", () => {
    expect(toCmdError("falhou")).toEqual({ kind: "other", message: "falhou" });
    expect(toCmdError({ kind: "network", message: "m" }).kind).toBe("network");
  });
});

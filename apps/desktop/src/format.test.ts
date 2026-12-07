import { describe, expect, it } from "vitest";
import type { CpuSample_Deserialize as CpuSample } from "./bindings";
import { toCpuView } from "./format";

const base: CpuSample = {
  value: 12.34,
  unavailableReason: null,
  unit: "%",
  windowMs: 1000,
  source: "PDH",
};

describe("toCpuView", () => {
  it("formata o valor com uma casa decimal e vírgula", () => {
    expect(toCpuView(base)).toMatchObject({ kind: "value", text: "12,3", unit: "%" });
  });

  it("usa o separador decimal do idioma", () => {
    expect(toCpuView(base, "en")).toMatchObject({ text: "12.3" });
  });

  it("mantém o motivo quando indisponível e não inventa valor", () => {
    const view = toCpuView({ ...base, value: null, unavailableReason: "sem dado" });
    expect(view).toEqual({ kind: "unavailable", reason: "sem dado", source: "PDH" });
  });
});

import { formatBytes, splitUptime } from "./format";

describe("formatBytes", () => {
  it("usa unidades binárias e o separador do idioma", () => {
    expect(formatBytes(1536, "pt-BR")).toBe("1,5 KiB");
    expect(formatBytes(8 * 1024 ** 3, "en")).toBe("8.0 GiB");
    expect(formatBytes(512, "en")).toBe("512 B");
  });
});

describe("splitUptime", () => {
  it("separa dias, horas e minutos sem arredondar para cima", () => {
    expect(splitUptime(90061)).toEqual({ days: 1, hours: 1, minutes: 1, seconds: 1 });
    expect(splitUptime(59)).toEqual({ days: 0, hours: 0, minutes: 0, seconds: 59 });
    expect(splitUptime(-5)).toEqual({ days: 0, hours: 0, minutes: 0, seconds: 0 });
  });
});

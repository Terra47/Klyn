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

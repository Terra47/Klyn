import { describe, expect, it } from "vitest";
import type { ProcessDto_Deserialize as Process } from "../bindings";
import { filterProcesses, HIGH_MEMORY_BYTES, isHighMemory } from "./processes";

const p = (over: Partial<Process>): Process => ({
  pid: 1,
  name: "a.exe",
  path: null,
  workingSetBytes: 10,
  threads: 1,
  partlyDenied: false,
  protected: false,
  ...over,
});

describe("isHighMemory", () => {
  it("destaca a partir de 1 GiB e nunca sem dado", () => {
    expect(isHighMemory(p({ workingSetBytes: HIGH_MEMORY_BYTES }))).toBe(true);
    expect(isHighMemory(p({ workingSetBytes: HIGH_MEMORY_BYTES - 1 }))).toBe(false);
    expect(isHighMemory(p({ workingSetBytes: null }))).toBe(false);
  });
});

describe("filterProcesses", () => {
  const rows = [
    p({ pid: 10, name: "Chrome.exe", path: "C:\\Apps\\chrome.exe" }),
    p({ pid: 11, name: "svchost.exe" }),
  ];
  it("busca por nome sem diferenciar maiúsculas", () => {
    expect(filterProcesses(rows, "chrome").map((r) => r.pid)).toEqual([10]);
  });
  it("busca por caminho e por PID exato", () => {
    expect(filterProcesses(rows, "\\apps\\").map((r) => r.pid)).toEqual([10]);
    expect(filterProcesses(rows, "11").map((r) => r.pid)).toEqual([11]);
  });
  it("consulta vazia devolve tudo", () => {
    expect(filterProcesses(rows, "  ")).toHaveLength(2);
  });
});

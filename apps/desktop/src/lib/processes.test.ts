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
  frozen: false,
  efficiency: false,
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

import { applyProcessFilter, groupProcesses, isSystemProcess, sortBy } from "./processes";

const mk = (over: Partial<Process>): Process =>
  ({
    pid: 1,
    name: "a.exe",
    path: "C:\\Program Files\\A\\a.exe",
    workingSetBytes: 100,
    cpuPercent: 1,
    threads: 2,
    partlyDenied: false,
    protected: false,
    ...over,
  }) as Process;

describe("filtros e grupos", () => {
  const rows = [
    mk({ pid: 1, name: "chrome.exe", workingSetBytes: 2 * 1024 ** 3 }),
    mk({ pid: 2, name: "chrome.exe", workingSetBytes: 500, cpuPercent: 3, threads: 4 }),
    mk({ pid: 3, name: "csrss.exe", protected: true, path: null }),
    mk({ pid: 4, name: "svchost.exe", path: "C:\\Windows\\System32\\svchost.exe" }),
    mk({ pid: 5, name: "denied.exe", workingSetBytes: null, cpuPercent: null }),
  ];

  it("Aplicativos esconde protegidos, sem caminho e pasta do Windows", () => {
    expect(rows.filter(isSystemProcess).map((p) => p.pid)).toEqual([3, 4]);
    const apps = applyProcessFilter(rows, "apps", new Set());
    expect(apps.map((p) => p.pid)).toEqual([1, 2, 5]);
    expect(applyProcessFilter(rows, "all", new Set())).toHaveLength(5);
  });

  it("Destaque e Modo Foco", () => {
    expect(applyProcessFilter(rows, "high", new Set()).map((p) => p.pid)).toEqual([1]);
    expect(applyProcessFilter(rows, "focus", new Set(["chrome.exe"])).map((p) => p.pid)).toEqual([
      1, 2,
    ]);
  });

  it("agrupa pelo executável e soma sem inventar valores", () => {
    const groups = groupProcesses(rows);
    const g = groups.find((x) => x.key === "chrome.exe");
    if (!g) throw new Error("grupo ausente");
    expect(g.members).toHaveLength(2);
    expect(g.workingSetBytes).toBe(2 * 1024 ** 3 + 500);
    expect(g.cpuPercent).toBe(4);
    expect(g.threads).toBe(6);
    const d = groups.find((x) => x.key === "denied.exe");
    if (!d) throw new Error("grupo ausente");
    expect(d.workingSetBytes).toBeNull();
    expect(d.cpuPercent).toBeNull();
  });

  it("ordena com ausentes sempre no fim", () => {
    expect(sortBy(rows, "memory", "desc").map((p) => p.pid)[0]).toBe(1);
    expect(sortBy(rows, "memory", "desc").at(-1)?.pid).toBe(5);
    expect(sortBy(rows, "memory", "asc").at(-1)?.pid).toBe(5);
  });
});

import { groupGrowthState, growthState } from "./processes";

describe("coluna Crescimento", () => {
  const MIB = 1024 * 1024;
  it("indício, coleta em andamento, estável e sem dado", () => {
    expect(growthState(mk({ growthBytesPerMinute: 8 * MIB, growthObservedMinutes: 10 })).kind).toBe(
      "leak",
    );
    expect(growthState(mk({ growthCollectingMinutes: 4, growthDeltaBytes: 8 * MIB }))).toEqual({
      kind: "collecting",
      minutes: 4,
    });
    expect(growthState(mk({ growthCollectingMinutes: 12, growthDeltaBytes: 2 * MIB }))).toEqual({
      kind: "delta",
      bytes: 2 * MIB,
    });
    expect(growthState(mk({})).kind).toBe("none");
  });

  it("um filho com indício sobe para a linha do app", () => {
    const g = groupGrowthState([
      mk({ pid: 1, growthCollectingMinutes: 3 }),
      mk({ pid: 2, growthBytesPerMinute: 5 * MIB, growthObservedMinutes: 11 }),
    ]);
    expect(g).toEqual({ kind: "leak", bytesPerMinute: 5 * MIB, minutes: 11 });
  });
});

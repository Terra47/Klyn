import { describe, expect, it } from "vitest";
import type { ScanReportDto } from "../bindings";
import { removePaths } from "./scanReport";

const base = {
  mode: "complete",
  roots: ["C:\\"],
  files: 100,
  bytes: 1000,
  byKind: [
    { kind: "video", files: 2, bytes: 600 },
    { kind: "other", files: 98, bytes: 400 },
  ],
  bigFiles: [
    { path: "C:\\a.mkv", sizeBytes: 400, kind: "video", modifiedMs: 1, blocked: null },
    { path: "C:\\b.mkv", sizeBytes: 200, kind: "video", modifiedMs: 1, blocked: null },
  ],
  bigFolders: [],
  topFolders: [],
  oldFiles: [{ path: "C:\\a.mkv", sizeBytes: 400, kind: "video", modifiedMs: 1, blocked: null }],
  duplicates: [
    {
      sizeBytes: 50,
      wastedBytes: 100,
      copies: [
        { path: "C:\\x1", modifiedMs: 1, blocked: null },
        { path: "C:\\x2", modifiedMs: 1, blocked: null },
        { path: "C:\\x3", modifiedMs: 1, blocked: null },
      ],
    },
  ],
  unreadableDirs: 0,
  skippedLinks: 0,
  cancelled: false,
  duplicatesChecked: true,
  growth: [],
  growthSinceMs: null,
  finishedMs: 5,
} as unknown as ScanReportDto;

describe("removePaths", () => {
  it("sem caminhos devolve o mesmo relatório", () => {
    expect(removePaths(base, [])).toBe(base);
  });

  it("tira o arquivo das listas e ajusta totais e tipo, contando uma vez só", () => {
    const r = removePaths(base, ["C:\\a.mkv"]);
    expect(r.bigFiles.map((f) => f.path)).toEqual(["C:\\b.mkv"]);
    expect(r.oldFiles).toEqual([]);
    expect(r.files).toBe(99);
    expect(r.bytes).toBe(600);
    expect(r.byKind[0]).toMatchObject({ kind: "video", files: 1, bytes: 200 });
  });

  it("duplicados: recalcula o desperdício e some com o conjunto que sobra com uma cópia", () => {
    const one = removePaths(base, ["C:\\x1"]);
    expect(one.duplicates[0]?.copies).toHaveLength(2);
    expect(one.duplicates[0]?.wastedBytes).toBe(50);
    expect(one.files).toBe(99);
    expect(one.bytes).toBe(950);
    const two = removePaths(base, ["C:\\x1", "C:\\x2"]);
    expect(two.duplicates).toEqual([]);
  });

  it("caminho que não está no relatório não muda nada além da lista", () => {
    const r = removePaths(base, ["C:\\zzz"]);
    expect(r.files).toBe(100);
    expect(r.bytes).toBe(1000);
  });
});

import { describe, expect, it } from "vitest";
import { ordered, type Hit } from "./FileHitList";

const h = (path: string, sizeBytes: number | null, modifiedMs?: number | null): Hit => ({
  path,
  sizeBytes,
  modifiedMs,
  kind: "other",
});

describe("ordenação dos resultados", () => {
  const hits = [h("b.mp4", 5, 200), h("a.iso", 50, 100), h("c.log", null, null), h("d.zip", 20)];
  it("maior primeiro, sem tamanho por último", () => {
    expect(ordered(hits, "size").map((x) => x.path)).toEqual(["a.iso", "d.zip", "b.mp4", "c.log"]);
  });
  it("mais antigos e mais recentes mandam os sem data para o fim", () => {
    expect(
      ordered(hits, "oldest")
        .map((x) => x.path)
        .slice(0, 2),
    ).toEqual(["a.iso", "b.mp4"]);
    expect(
      ordered(hits, "newest")
        .map((x) => x.path)
        .slice(0, 2),
    ).toEqual(["b.mp4", "a.iso"]);
    expect(ordered(hits, "oldest").at(-1)?.modifiedMs ?? null).toBeNull();
  });
  it("por nome", () => {
    expect(ordered(hits, "name").map((x) => x.path)).toEqual(["a.iso", "b.mp4", "c.log", "d.zip"]);
  });
});

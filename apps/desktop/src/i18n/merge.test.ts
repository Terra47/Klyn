import { describe, expect, it } from "vitest";
import { mergeMessages } from "./index";
import { linuxEn } from "./locales/linux.en";
import { linuxPtBR } from "./locales/linux.pt-BR";
import { en } from "./locales/en";
import { ptBR } from "./locales/pt-BR";

type Tree = { [key: string]: string | Tree };

function paths(tree: Tree, prefix = ""): string[] {
  return Object.entries(tree).flatMap(([k, v]) =>
    typeof v === "string" ? [prefix + k] : paths(v, `${prefix}${k}.`),
  );
}

describe("mergeMessages", () => {
  it("sobrepõe só as chaves informadas", () => {
    const m = mergeMessages({ a: { b: "1", c: "2" }, d: "3" }, { a: { b: "x" } });
    expect(m).toEqual({ a: { b: "x", c: "2" }, d: "3" });
  });
});

describe("textos do Linux", () => {
  it("só sobrepõem chaves que existem na base", () => {
    const base = (t: Tree) => new Set(paths(t));
    const enSet = base(en as unknown as Tree);
    const ptSet = base(ptBR as Tree);
    expect(paths(linuxEn).filter((p) => !enSet.has(p))).toEqual([]);
    expect(paths(linuxPtBR).filter((p) => !ptSet.has(p))).toEqual([]);
  });
  it("têm as mesmas chaves nos dois idiomas", () => {
    expect(paths(linuxEn).sort()).toEqual(paths(linuxPtBR).sort());
  });
  it("não usam travessões", () => {
    const all = JSON.stringify([linuxEn, linuxPtBR]);
    expect(all).not.toMatch(/[—–]/);
  });
});

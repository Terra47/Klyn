import { describe, expect, it } from "vitest";
import { scanSuggestions, type ScanFacts } from "./scanSuggestions";

const MB = 1024 * 1024;
const base: ScanFacts = {
  kinds: [],
  oldBytes: 0,
  oldCount: 0,
  duplicateWasted: 0,
  duplicateSets: 0,
  duplicatesChecked: true,
};

describe("scanSuggestions", () => {
  it("suggests nothing when nothing is big enough", () => {
    expect(scanSuggestions(base)).toEqual([]);
  });

  it("orders by size and never invents duplicates that were not checked", () => {
    const out = scanSuggestions({
      ...base,
      duplicatesChecked: false,
      duplicateWasted: 5000 * MB,
      oldBytes: 300 * MB,
      oldCount: 3,
      kinds: [{ kind: "installer", bytes: 900 * MB }],
    });
    expect(out.map((s) => s.id)).toEqual(["installers", "old"]);
  });

  it("cada sugestão de arquivos abre a lista já filtrada pelo seu tipo", () => {
    const out = scanSuggestions({
      ...base,
      kinds: [
        { kind: "installer", bytes: 900 * MB },
        { kind: "log", bytes: 400 * MB },
      ],
    });
    expect(out.map((s) => [s.id, s.kind])).toEqual([
      ["installers", "installer"],
      ["logs", "log"],
    ]);
  });

  it("marks reviewed-by-hand groups as medium risk and clutter as low", () => {
    const out = scanSuggestions({
      ...base,
      duplicateWasted: 100 * MB,
      duplicateSets: 4,
      kinds: [{ kind: "log", bytes: 400 * MB }],
    });
    expect(out.find((s) => s.id === "duplicates")?.risk).toBe("medium");
    expect(out.find((s) => s.id === "logs")?.risk).toBe("low");
  });
});

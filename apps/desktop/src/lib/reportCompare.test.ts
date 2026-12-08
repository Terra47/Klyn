import { describe, expect, it } from "vitest";
import { compareReports } from "./reportCompare";

const base = [
  "# Relatório",
  "",
  "Gerado em: 08/12/2026 (2026-12-08T10:00:00.000Z)",
  "",
  "## Resumo",
  "- Memória: 40 %",
].join("\n");

describe("compareReports", () => {
  it("ignores the generation stamp and reports changed lines", () => {
    const after = base
      .replace("2026-12-08T10:00:00.000Z", "2026-12-09T11:00:00.000Z")
      .replace("40 %", "55 %");
    expect(compareReports(base, after)).toEqual({
      added: ["- Memória: 55 %"],
      removed: ["- Memória: 40 %"],
    });
  });
  it("is empty for identical reports", () => {
    expect(compareReports(base, base)).toEqual({ added: [], removed: [] });
  });
});

/** O que a varredura achou, no formato mínimo que as sugestões usam. */
export type ScanFacts = {
  kinds: { kind: string; bytes: number }[];
  oldBytes: number;
  oldCount: number;
  duplicateWasted: number;
  duplicateSets: number;
  duplicatesChecked: boolean;
};

export type Suggestion = {
  /** Código estável; a interface traduz título e motivo a partir dele. */
  id: "duplicates" | "old" | "installers" | "diskImages" | "logs" | "archives";
  bytes: number;
  count?: number;
  risk: "low" | "medium";
  /** Aba de resultados onde o usuário vê e escolhe os itens. */
  view: "duplicates" | "old" | "files";
  /** Tipo de arquivo que a lista aberta já vem filtrando (só na aba de arquivos). */
  kind?: string;
};

const MB = 1024 * 1024;

/**
 * Sugestões a partir do que foi medido. Cada uma traz o tamanho real, um motivo e o risco.
 * Nada é feito sozinho: a pessoa abre a lista, escolhe e confirma.
 */
export function scanSuggestions(f: ScanFacts): Suggestion[] {
  const bytes = (k: string) => f.kinds.find((x) => x.kind === k)?.bytes ?? 0;
  const out: Suggestion[] = [];
  if (f.duplicatesChecked && f.duplicateWasted >= 10 * MB) {
    out.push({
      id: "duplicates",
      bytes: f.duplicateWasted,
      count: f.duplicateSets,
      risk: "medium",
      view: "duplicates",
    });
  }
  if (f.oldBytes >= 200 * MB) {
    out.push({ id: "old", bytes: f.oldBytes, count: f.oldCount, risk: "medium", view: "old" });
  }
  if (bytes("installer") >= 500 * MB) {
    out.push({
      id: "installers",
      bytes: bytes("installer"),
      risk: "low",
      view: "files",
      kind: "installer",
    });
  }
  if (bytes("diskImage") >= 1024 * MB) {
    out.push({
      id: "diskImages",
      bytes: bytes("diskImage"),
      risk: "low",
      view: "files",
      kind: "diskImage",
    });
  }
  if (bytes("log") >= 200 * MB) {
    out.push({ id: "logs", bytes: bytes("log"), risk: "low", view: "files", kind: "log" });
  }
  if (bytes("archive") >= 1024 * MB) {
    out.push({
      id: "archives",
      bytes: bytes("archive"),
      risk: "low",
      view: "files",
      kind: "archive",
    });
  }
  return out.sort((a, b) => b.bytes - a.bytes);
}

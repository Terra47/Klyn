export type Diff = { added: string[]; removed: string[] };

/** Linhas que mudam de valor entre relatórios (a data de geração é ignorada). */
const IGNORED = /^\s*[A-Za-zÀ-ÿ ]+:\s.*\(\d{4}-\d{2}-\d{2}T[\d:.]+Z\)\s*$/;

function lines(report: string): string[] {
  return report
    .split(/\r?\n/)
    .map((l) => l.trimEnd())
    .filter((l) => l.trim() !== "" && !IGNORED.test(l));
}

/**
 * Compara dois relatórios em Markdown linha a linha: o que deixou de existir e o que apareceu.
 * Linhas iguais e repetidas contam por quantidade; títulos de seção aparecem na lista para
 * situar a mudança.
 */
export function compareReports(before: string, after: string): Diff {
  const count = (list: string[]) => {
    const m = new Map<string, number>();
    for (const l of list) m.set(l, (m.get(l) ?? 0) + 1);
    return m;
  };
  const b = count(lines(before));
  const a = count(lines(after));
  const removed: string[] = [];
  const added: string[] = [];
  for (const [l, n] of b) for (let i = 0; i < n - (a.get(l) ?? 0); i++) removed.push(l);
  for (const [l, n] of a) for (let i = 0; i < n - (b.get(l) ?? 0); i++) added.push(l);
  return { added, removed };
}

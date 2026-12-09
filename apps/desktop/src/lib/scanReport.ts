import type { ScanReportDto } from "../bindings";

type Report = ScanReportDto;

/**
 * Tira de um relatório de varredura os arquivos que a pessoa acabou de limpar ou mover, sem
 * varrer de novo. Ajusta as listas e os totais (quantidade e bytes, geral e por tipo). Pastas
 * maiores e crescimento não mudam: continuam como na varredura, por isso a tela mostra a data.
 */
export function removePaths(report: Report, removed: readonly string[]): Report {
  if (removed.length === 0) return report;
  const gone = new Set(removed);
  const sizes = new Map<string, { bytes: number; kind: string | null }>();
  for (const f of [...report.bigFiles, ...report.oldFiles])
    if (gone.has(f.path) && !sizes.has(f.path))
      sizes.set(f.path, { bytes: f.sizeBytes ?? 0, kind: f.kind });
  for (const d of report.duplicates)
    for (const c of d.copies)
      if (gone.has(c.path) && !sizes.has(c.path))
        sizes.set(c.path, { bytes: d.sizeBytes ?? 0, kind: null });

  let bytes = 0;
  const byKind = new Map<string, { files: number; bytes: number }>();
  for (const { bytes: b, kind } of sizes.values()) {
    bytes += b;
    if (kind) {
      const k = byKind.get(kind) ?? { files: 0, bytes: 0 };
      byKind.set(kind, { files: k.files + 1, bytes: k.bytes + b });
    }
  }

  const duplicates = report.duplicates.flatMap((d) => {
    const copies = d.copies.filter((c) => !gone.has(c.path));
    if (copies.length < 2) return [];
    return [{ ...d, copies, wastedBytes: (d.sizeBytes ?? 0) * (copies.length - 1) }];
  });

  return {
    ...report,
    files: Math.max(0, (report.files ?? 0) - sizes.size),
    bytes: Math.max(0, (report.bytes ?? 0) - bytes),
    byKind: report.byKind.map((k) => {
      const cut = byKind.get(k.kind);
      return cut
        ? {
            ...k,
            files: Math.max(0, (k.files ?? 0) - cut.files),
            bytes: Math.max(0, (k.bytes ?? 0) - cut.bytes),
          }
        : k;
    }),
    bigFiles: report.bigFiles.filter((f) => !gone.has(f.path)),
    oldFiles: report.oldFiles.filter((f) => !gone.has(f.path)),
    duplicates,
  } as Report;
}

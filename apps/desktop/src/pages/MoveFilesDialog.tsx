import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../components/ui/Button";
import { Select } from "../components/ui/Select";
import { TextField } from "../components/ui/TextField";
import { useToast } from "../components/ui/Toast";
import { commands, type MoveItemDto, type VolumeDto_Serialize } from "../bindings";
import { formatBytes } from "../format";

const CUSTOM = "__custom";
const DEFAULT_FOLDER = "Arquivos movidos pelo Klyn";

/** Junta o disco escolhido e o nome da pasta num caminho do Windows, sem barras repetidas. */
export function destinationPath(mount: string, folder: string): string {
  const base = mount.replace(/[\\/]+$/, "");
  const sub = folder.replace(/^[\\/]+|[\\/]+$/g, "");
  return sub ? `${base}\\${sub}` : `${base}\\`;
}

/**
 * Mover arquivos para outro disco ou pasta. Cada arquivo é copiado, relido e comparado antes de o
 * original sair; se algo falhar, o original continua onde estava.
 */
export function MoveFilesDialog({
  paths,
  totalBytes,
  onClose,
  onDone,
}: {
  paths: string[];
  totalBytes: number;
  onClose: () => void;
  /** Recebe os caminhos de origem que foram movidos de verdade. */
  onDone: (moved: string[]) => void;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const toast = useToast();
  const [volumes, setVolumes] = useState<VolumeDto_Serialize[]>([]);
  const [where, setWhere] = useState("");
  const [folder, setFolder] = useState(DEFAULT_FOLDER);
  const [custom, setCustom] = useState("");
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<MoveItemDto[] | null>(null);
  const [movedSoFar, setMovedSoFar] = useState<string[]>([]);

  useEffect(() => {
    void commands.listVolumes().then((r) => {
      if (r.status === "ok") {
        setVolumes(r.data);
        // Prefere um disco diferente do primeiro arquivo; senão, o primeiro da lista.
        const first = paths[0]?.slice(0, 1).toUpperCase() ?? "";
        const other = r.data.find((v) => !v.mount.toUpperCase().startsWith(first));
        setWhere((w) => w || (other ?? r.data[0])?.mount || CUSTOM);
      }
    });
  }, [paths]);

  const chosen = volumes.find((v) => v.mount === where);
  const dest = where === CUSTOM ? custom.trim() : destinationPath(where, folder);
  const tooBig = chosen?.freeBytes != null && totalBytes > chosen.freeBytes;
  const options = useMemo(
    () => [
      ...volumes.map((v) => ({
        value: v.mount,
        label:
          v.freeBytes == null
            ? v.mount
            : `${v.mount} · ${t("move.free", { size: formatBytes(v.freeBytes, locale) })}`,
      })),
      { value: CUSTOM, label: t("move.otherFolder") },
    ],
    [volumes, t, locale],
  );

  const run = async () => {
    setBusy(true);
    const r = await commands.moveFilesVerified(paths, dest);
    setBusy(false);
    if (r.status === "error") {
      toast("failure", t("move.failed", { reason: r.error }));
      return;
    }
    const items = r.data.items;
    const moved = items.filter((i) => i.status === "moved").length;
    toast(
      moved === items.length ? "success" : moved === 0 ? "failure" : "partial",
      t("move.result", { ok: moved, total: items.length }),
    );
    const movedPaths = items.filter((i) => i.status === "moved").map((i) => i.path);
    if (moved === items.length) {
      onDone(movedPaths);
      return;
    }
    setMovedSoFar(movedPaths);
    setReport(items.filter((i) => i.status !== "moved"));
  };

  if (report) {
    return (
      <section className="klyn-rise border-t border-border pt-6">
        <h3 className="text-lg font-semibold">{t("move.reportTitle")}</h3>
        <p className="mt-1 text-xs text-muted">{t("move.reportHint")}</p>
        <ul className="mt-3 divide-y divide-border text-sm">
          {report.map((i) => (
            <li key={i.path} className="py-2">
              <p className="selectable truncate" title={i.path}>
                {i.path}
              </p>
              <p className="text-xs text-muted">
                {i.status === "copiedOriginalKept" ? t("move.keptCopy") : t("move.notMoved")}
                {i.detail ? ` · ${i.detail}` : ""}
              </p>
            </li>
          ))}
        </ul>
        <div className="mt-6 flex justify-end">
          <Button onClick={() => onDone(movedSoFar)}>{t("move.close")}</Button>
        </div>
      </section>
    );
  }

  return (
    <section className="klyn-rise border-t border-border pt-6" aria-labelledby="move-title">
      <h3 id="move-title" className="text-lg font-semibold">
        {t("move.title", { count: paths.length, size: formatBytes(totalBytes, locale) })}
      </h3>
      <p className="mt-1 text-xs text-muted">{t("move.intro")}</p>
      <div className="mt-4 grid gap-4 sm:grid-cols-2">
        <Select label={t("move.where")} options={options} value={where} onValueChange={setWhere} />
        {where === CUSTOM ? (
          <TextField
            label={t("move.folderPath")}
            value={custom}
            placeholder="D:\Arquivos frios"
            onChange={(e) => setCustom(e.target.value)}
          />
        ) : (
          <TextField
            label={t("move.folder")}
            value={folder}
            onChange={(e) => setFolder(e.target.value)}
          />
        )}
      </div>
      <p className="selectable mt-3 text-xs text-muted">{t("move.to", { path: dest || "—" })}</p>
      {tooBig && (
        <p role="alert" className="mt-3 border-l-2 border-text pl-4 text-sm">
          {t("move.noSpace")}
        </p>
      )}
      <ul className="mt-4 max-h-48 divide-y divide-border overflow-auto text-sm">
        {paths.map((p) => (
          <li key={p} className="selectable truncate py-1" title={p}>
            {p}
          </li>
        ))}
      </ul>
      <div className="mt-6 flex justify-end gap-3">
        <Button variant="secondary" onClick={onClose} disabled={busy}>
          {t("move.cancel")}
        </Button>
        <Button onClick={() => void run()} disabled={busy || tooBig || dest.length < 3}>
          {busy ? t("move.moving") : t("move.confirm")}
        </Button>
      </div>
    </section>
  );
}

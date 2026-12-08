import * as Dialog from "@radix-ui/react-dialog";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type QuarantineItemDto } from "../bindings";
import { Button } from "../components/ui/Button";
import { useToast } from "../components/ui/Toast";

type Props = {
  open: boolean;
  onClose: () => void;
  /** Caminhos originais dos itens da ação registrada no log. */
  paths: string[];
};

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/**
 * Pop-up de restauração, aberto a partir de uma linha do log de Atividade recente.
 * Mostra o que ainda está na quarentena, abre a pasta de origem e restaura ao local original.
 */
export function RestoreDialog({ open, onClose, paths }: Props) {
  const { t } = useTranslation();
  const toast = useToast();
  const [items, setItems] = useState<QuarantineItemDto[] | null>(null);
  const [busy, setBusy] = useState<number | null>(null);

  const load = useCallback(async () => {
    const r = await commands.quarantineList();
    setItems(r.status === "ok" ? r.data : []);
  }, []);

  useEffect(() => {
    if (open) {
      setItems(null);
      void load();
    }
  }, [open, load]);

  const find = (path: string) => items?.find((q) => same(q.originalPath, path)) ?? null;

  async function restore(q: QuarantineItemDto) {
    setBusy(q.id ?? null);
    const r = await commands.quarantineRestore(q.id);
    setBusy(null);
    if (r.status === "ok") {
      toast("success", t("restore.done"));
      await load();
    } else toast("failure", t("restore.failed", { reason: r.error }));
  }

  async function openFolder(path: string) {
    const r = await commands.openItemFolder(path);
    if (r.status === "error") toast("failure", t("restore.openFailed", { reason: r.error }));
  }

  return (
    <Dialog.Root open={open} onOpenChange={(v) => !v && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/60" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 flex max-h-[85vh] w-[38rem] max-w-[92vw] -translate-x-1/2 -translate-y-1/2 flex-col rounded-lg border border-border bg-surface p-6 shadow-[var(--shadow-md)]">
          <Dialog.Title className="text-lg font-semibold">{t("restore.title")}</Dialog.Title>
          <Dialog.Description className="mt-1 text-sm text-muted">
            {t("restore.hint")}
          </Dialog.Description>
          {items === null ? (
            <p className="mt-4 text-sm text-muted">{t("cpu.waiting")}</p>
          ) : (
            <ul className="mt-4 flex min-h-0 flex-1 flex-col divide-y divide-border overflow-y-auto border-y border-border">
              {paths.map((p) => {
                const q = find(p);
                return (
                  <li key={p} className="flex items-center justify-between gap-4 py-3">
                    <div className="min-w-0">
                      <p className="selectable truncate font-mono text-xs" title={p}>
                        {p}
                      </p>
                      <p className="mt-0.5 text-xs text-muted">
                        {q ? t("restore.inQuarantine") : t("restore.notThere")}
                      </p>
                    </div>
                    <div className="flex shrink-0 gap-2">
                      <Button variant="secondary" onClick={() => void openFolder(p)}>
                        {t("restore.openFolder")}
                      </Button>
                      {q && (
                        <Button disabled={busy === q.id} onClick={() => void restore(q)}>
                          {t("restore.restore")}
                        </Button>
                      )}
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
          <div className="mt-5 flex justify-end">
            <Button variant="secondary" onClick={onClose}>
              {t("restore.close")}
            </Button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

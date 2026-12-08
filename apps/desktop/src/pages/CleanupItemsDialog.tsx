import * as Dialog from "@radix-ui/react-dialog";
import { useMemo, useState, type Dispatch, type SetStateAction } from "react";
import { useTranslation } from "react-i18next";
import type { CleanupCandidateDto as Candidate } from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { formatBytes } from "../format";

type Props = {
  open: boolean;
  onClose: () => void;
  name: string;
  items: Candidate[] | null;
  selected: Set<string>;
  setSelected: Dispatch<SetStateAction<Set<string>>>;
  needsElevation: boolean;
  /** Exclusão permanente ligada nas Configurações (as pastas do sistema só aceitam esse destino). */
  permanentSetting: boolean;
  onReview: (destination: "quarantine" | "permanent") => void;
};

/** Pop-up de "Ver itens": escolher o que limpar e para onde vai. Nada acontece sem a revisão. */
export function CleanupItemsDialog({
  open,
  onClose,
  name,
  items,
  selected,
  setSelected,
  needsElevation,
  permanentSetting,
  onReview,
}: Props) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [looseOpen, setLooseOpen] = useState(false);
  // Pastas primeiro, da que mais pesa para a que menos pesa; os arquivos soltos viram um grupo só
  // (marcar o grupo marca todos), para ver logo o que está pesando antes da lista miúda.
  const grouped = useMemo(() => {
    const list = items ?? [];
    const bySize = (a: Candidate, b: Candidate) => (b.bytes ?? 0) - (a.bytes ?? 0);
    const folders = list.filter((i) => i.isDir).sort(bySize);
    const loose = list.filter((i) => !i.isDir).sort(bySize);
    return { folders, loose, looseBytes: loose.reduce((n, i) => n + (i.bytes ?? 0), 0) };
  }, [items]);
  const setMany = (paths: string[], on: boolean) =>
    setSelected((prev) => {
      const next = new Set(prev);
      for (const p of paths) {
        if (on) next.add(p);
        else next.delete(p);
      }
      return next;
    });
  const all = items !== null && items.length > 0 && items.every((i) => selected.has(i.path));
  const blocked = needsElevation && !permanentSetting;
  return (
    <Dialog.Root open={open} onOpenChange={(v) => !v && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-40 bg-black/60" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 flex max-h-[85vh] w-[36rem] max-w-[92vw] -translate-x-1/2 -translate-y-1/2 flex-col rounded-lg border border-border bg-surface p-6 shadow-[var(--shadow-md)]">
          <Dialog.Title className="text-lg font-semibold">{name}</Dialog.Title>
          <Dialog.Description className="mt-1 text-sm text-muted">
            {t("storage.cleanup.dialogHint")}
          </Dialog.Description>
          {items === null ? (
            <p className="mt-4 text-sm text-muted">{t("cpu.waiting")}</p>
          ) : items.length === 0 ? (
            <p className="mt-4 text-sm text-muted">{t("storage.cleanup.noItems")}</p>
          ) : (
            <>
              <div className="mt-4 border-b border-border pb-3">
                <Checkbox
                  label={t("storage.cleanup.selectAll", { count: items.length })}
                  checked={all}
                  disabled={blocked}
                  onCheckedChange={(v) =>
                    setSelected(v ? new Set(items.map((i) => i.path)) : new Set())
                  }
                />
              </div>
              <div className="mt-3 flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto pr-1">
                {grouped.folders.length > 0 && (
                  <p className="text-xs text-muted">
                    {t("storage.cleanup.foldersFirst", { count: grouped.folders.length })}
                  </p>
                )}
                <ul className="flex flex-col gap-2">
                  {grouped.folders.map((i) => (
                    <li key={i.path}>
                      <Checkbox
                        label={`${i.name} \\ · ${formatBytes(i.bytes ?? 0, locale)}`}
                        checked={selected.has(i.path)}
                        disabled={blocked}
                        onCheckedChange={(v) => setMany([i.path], v)}
                      />
                    </li>
                  ))}
                </ul>
                {grouped.loose.length > 0 && (
                  <div className="border-t border-border pt-2">
                    <Checkbox
                      label={t("storage.cleanup.looseGroup", {
                        count: grouped.loose.length,
                        size: formatBytes(grouped.looseBytes, locale),
                      })}
                      checked={grouped.loose.every((i) => selected.has(i.path))}
                      disabled={blocked}
                      onCheckedChange={(v) =>
                        setMany(
                          grouped.loose.map((i) => i.path),
                          v,
                        )
                      }
                    />
                    <button
                      type="button"
                      className="mt-1 pl-8 text-xs text-muted underline underline-offset-4 hover:text-text"
                      aria-expanded={looseOpen}
                      onClick={() => setLooseOpen((o) => !o)}
                    >
                      {looseOpen ? t("storage.cleanup.looseHide") : t("storage.cleanup.looseShow")}
                    </button>
                    {looseOpen && (
                      <ul className="mt-2 flex flex-col gap-2 pl-8">
                        {grouped.loose.map((i) => (
                          <li key={i.path}>
                            <Checkbox
                              label={`${i.name} · ${formatBytes(i.bytes ?? 0, locale)}`}
                              checked={selected.has(i.path)}
                              disabled={blocked}
                              onCheckedChange={(v) => setMany([i.path], v)}
                            />
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                )}
              </div>
              {blocked && (
                <p className="mt-3 text-xs text-muted">{t("storage.cleanup.needsPermanent")}</p>
              )}
            </>
          )}
          <div className="mt-5 flex flex-wrap justify-end gap-3">
            <Button variant="secondary" onClick={onClose}>
              {t("storage.cleanup.cancel")}
            </Button>
            {needsElevation ? (
              <Button
                disabled={blocked || selected.size === 0}
                onClick={() => onReview("permanent")}
              >
                {t("storage.cleanup.review", { count: selected.size })}
              </Button>
            ) : (
              <>
                <Button disabled={selected.size === 0} onClick={() => onReview("quarantine")}>
                  {t("storage.cleanup.toQuarantine", { count: selected.size })}
                </Button>
                <Button
                  variant="danger"
                  disabled={selected.size === 0}
                  onClick={() => onReview("permanent")}
                >
                  {t("storage.cleanup.cleanPermanent", { count: selected.size })}
                </Button>
              </>
            )}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

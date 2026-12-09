import * as Dialog from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type QuarantineItemDto as Item } from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { SearchField } from "../components/ui/SearchField";
import { useToast } from "../components/ui/Toast";
import { formatBytes, formatCount } from "../format";

type Ask = { ids: number[]; all: boolean } | null;

/**
 * Quarentena: na tela só um resumo e dois botões. A lista, com seleção e ações, fica num diálogo
 * que rola por dentro, para a página não crescer. Restaurar nunca sobrescreve nada.
 */
export function QuarantineList({
  refreshKey,
  onChanged,
}: {
  refreshKey: number;
  onChanged: () => void;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const toast = useToast();
  const [items, setItems] = useState<Item[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [busy, setBusy] = useState(false);
  const [ask, setAsk] = useState<Ask>(null);

  const load = useCallback(async () => {
    const r = await commands.quarantineList();
    if (r.status === "ok") {
      setItems(r.data);
      setFailed(null);
    } else setFailed(r.error);
  }, []);

  useEffect(() => {
    void load();
  }, [load, refreshKey]);

  const date = (ms: number | null | undefined) =>
    ms == null ? "-" : new Date(ms).toLocaleDateString(locale, { dateStyle: "medium" });

  const total = (items ?? []).reduce((n, i) => n + (i.sizeBytes ?? 0), 0);
  const soonest = (items ?? []).reduce<number | null>(
    (m, i) => (i.expiresAtMs == null ? m : m == null ? i.expiresAtMs : Math.min(m, i.expiresAtMs)),
    null,
  );

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = items ?? [];
    return q ? list.filter((i) => i.originalPath.toLowerCase().includes(q)) : list;
  }, [items, query]);
  const shownIds = shown.map((i) => i.id ?? 0);
  const allShownSelected = shownIds.length > 0 && shownIds.every((id) => selected.has(id));

  async function restore(ids: number[]) {
    setBusy(true);
    let ok = 0;
    const errors: string[] = [];
    for (const id of ids) {
      const r = await commands.quarantineRestore(id);
      if (r.status === "ok") ok += 1;
      else errors.push(r.error);
    }
    setBusy(false);
    setSelected(new Set());
    if (ok > 0) onChanged();
    toast(
      errors.length === 0 ? "success" : ok === 0 ? "failure" : "partial",
      errors.length === 0
        ? t("quarantine.restoredCount", { count: ok })
        : t("quarantine.restorePartial", { ok, bad: errors.length, reason: errors[0] ?? "" }),
    );
    await load();
  }

  async function purge(a: NonNullable<Ask>) {
    setAsk(null);
    setBusy(true);
    const r = await commands.quarantinePurge(a.ids);
    setBusy(false);
    setSelected(new Set());
    if (r.status === "ok") {
      const bad = r.data.failures.length;
      toast(
        bad === 0 ? "success" : "partial",
        t("quarantine.purged", {
          count: formatCount(r.data.purged ?? 0, locale),
          size: formatBytes(r.data.bytes ?? 0, locale),
        }) + (bad > 0 ? ` ${t("quarantine.purgeFailures", { count: bad })}` : ""),
      );
      onChanged();
    } else toast("failure", t("quarantine.purgeFailed", { reason: r.error }));
    await load();
  }

  const allIds = (items ?? []).map((i) => i.id ?? 0);
  const count = items?.length ?? 0;

  return (
    <section aria-labelledby="quarentena" className="border-t border-border pt-6">
      <h2 id="quarentena" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("quarantine.title")}
      </h2>
      <p className="mt-2 max-w-2xl text-xs text-muted">{t("quarantine.intro")}</p>
      {failed ? (
        <p role="alert" className="mt-3 border-l-2 border-text pl-4 text-sm">
          {t("quarantine.error", { reason: failed })}{" "}
          <button className="underline" onClick={() => void load()}>
            {t("quarantine.retry")}
          </button>
        </p>
      ) : items === null ? (
        <p className="mt-3 text-sm text-muted">{t("cpu.waiting")}</p>
      ) : count === 0 ? (
        <p className="mt-3 text-sm text-muted">{t("quarantine.empty")}</p>
      ) : (
        <div className="mt-4 flex flex-wrap items-center justify-between gap-4">
          <p className="text-sm">
            <span className="text-lg font-medium tabular-nums">
              {t("quarantine.summary", {
                count: formatCount(count, locale),
                size: formatBytes(total, locale),
              })}
            </span>
            <span className="mt-0.5 block text-xs text-muted">
              {t("quarantine.nextExpiry", { date: date(soonest) })}
            </span>
          </p>
          <div className="flex items-center gap-3">
            <Button variant="secondary" onClick={() => setOpen(true)}>
              {t("quarantine.open")}
            </Button>
            <Button
              variant="danger"
              disabled={busy}
              onClick={() => setAsk({ ids: allIds, all: true })}
            >
              {t("quarantine.deleteAll")}
            </Button>
          </div>
        </div>
      )}

      <Dialog.Root open={open} onOpenChange={setOpen}>
        <Dialog.Portal>
          <Dialog.Overlay className="fixed inset-0 z-40 bg-black/60" />
          <Dialog.Content className="fixed left-1/2 top-1/2 z-50 flex max-h-[85vh] w-[44rem] max-w-[92vw] -translate-x-1/2 -translate-y-1/2 flex-col rounded-lg border border-border bg-surface shadow-[var(--shadow-md)]">
            <div className="flex items-start justify-between gap-4 p-6 pb-3">
              <div>
                <Dialog.Title className="text-lg font-semibold">
                  {t("quarantine.title")}
                </Dialog.Title>
                <Dialog.Description className="mt-1 text-sm text-muted">
                  {t("quarantine.dialogHint")}
                </Dialog.Description>
              </div>
              <Dialog.Close
                aria-label={t("quarantine.close")}
                className="rounded-md p-1 text-muted hover:text-text"
              >
                <X aria-hidden size={18} />
              </Dialog.Close>
            </div>
            <div className="flex flex-wrap items-center gap-3 px-6 pb-3">
              <SearchField
                label={t("quarantine.search")}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                className="min-w-0 flex-1"
              />
              <Checkbox
                label={t("quarantine.selectAll")}
                checked={allShownSelected}
                onCheckedChange={(v) =>
                  setSelected(v ? new Set([...selected, ...shownIds]) : new Set())
                }
                disabled={shown.length === 0}
              />
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto border-y border-border px-6">
              {shown.length === 0 ? (
                <p className="py-8 text-center text-sm text-muted">
                  {count === 0 ? t("quarantine.empty") : t("quarantine.noMatch")}
                </p>
              ) : (
                <ul className="divide-y divide-border">
                  {shown.map((i) => (
                    <li key={i.id} className="flex items-start gap-3 py-3">
                      <Checkbox
                        label={i.originalPath}
                        hideLabel
                        checked={selected.has(i.id ?? 0)}
                        onCheckedChange={(v) =>
                          setSelected((prev) => {
                            const next = new Set(prev);
                            if (v) next.add(i.id ?? 0);
                            else next.delete(i.id ?? 0);
                            return next;
                          })
                        }
                      />
                      <div className="min-w-0 flex-1">
                        <p className="selectable truncate text-sm" title={i.originalPath}>
                          {i.originalPath}
                        </p>
                        <p className="text-xs text-muted">
                          {formatBytes(i.sizeBytes ?? 0, locale)} ·{" "}
                          {t("quarantine.until", { date: date(i.expiresAtMs) })}
                        </p>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </div>
            <div className="flex flex-wrap items-center justify-between gap-3 p-6 pt-4">
              <p className="text-xs text-muted" aria-live="polite">
                {t("quarantine.selected", { count: selected.size })}
              </p>
              <div className="flex gap-3">
                <Button
                  variant="secondary"
                  disabled={busy || selected.size === 0}
                  onClick={() => void restore([...selected])}
                >
                  {t("quarantine.restore")}
                </Button>
                <Button
                  variant="danger"
                  disabled={busy || selected.size === 0}
                  onClick={() => setAsk({ ids: [...selected], all: false })}
                >
                  {t("quarantine.deleteSelected")}
                </Button>
              </div>
            </div>
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>

      <ConfirmDialog
        open={ask !== null}
        onOpenChange={(v) => !v && setAsk(null)}
        danger
        title={t(ask?.all ? "quarantine.confirmAllTitle" : "quarantine.confirmTitle")}
        description={t("quarantine.confirmBody", { count: ask?.ids.length ?? 0 })}
        confirmLabel={t("quarantine.confirmYes")}
        cancelLabel={t("storage.cleanup.cancel")}
        onConfirm={() => ask && void purge(ask)}
      />
    </section>
  );
}

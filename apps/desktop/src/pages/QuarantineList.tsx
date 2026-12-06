import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type QuarantineItemDto as Item } from "../bindings";
import { Button } from "../components/ui/Button";
import { useToast } from "../components/ui/Toast";
import { formatBytes } from "../format";

/** Itens que o Klyn guardou em vez de apagar: dá para restaurar até o fim do prazo. */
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
  const [busy, setBusy] = useState<number | null>(null);

  const load = useCallback(async () => {
    const r = await commands.quarantineList();
    if (r.status === "ok") setItems(r.data);
    else toast("failure", t("quarantine.error", { reason: r.error }));
  }, [t, toast]);

  useEffect(() => {
    void load();
  }, [load, refreshKey]);

  const restore = async (item: Item) => {
    setBusy(item.id ?? 0);
    const r = await commands.quarantineRestore(item.id ?? 0);
    setBusy(null);
    if (r.status === "ok") {
      toast("success", t("quarantine.restored", { path: item.originalPath }));
      onChanged();
    } else {
      toast("failure", t("quarantine.restoreFailed", { reason: r.error }));
    }
    void load();
  };

  const date = (ms: number | null) =>
    ms == null ? "—" : new Date(ms).toLocaleDateString(locale, { dateStyle: "medium" });

  return (
    <section
      aria-labelledby="quarentena"
      className="rounded-lg border border-border bg-surface p-5"
    >
      <h2 id="quarentena" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("quarantine.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("quarantine.intro")}</p>
      {items === null ? (
        <p className="mt-3 text-sm text-muted">{t("cpu.waiting")}</p>
      ) : items.length === 0 ? (
        <p className="mt-3 text-sm text-muted">{t("quarantine.empty")}</p>
      ) : (
        <ul className="mt-3 flex flex-col gap-3">
          {items.map((i) => (
            <li key={i.id} className="flex items-start justify-between gap-3 text-sm">
              <div className="min-w-0">
                <p className="truncate" title={i.originalPath}>
                  {i.originalPath}
                </p>
                <p className="text-xs text-muted">
                  {formatBytes(i.sizeBytes ?? 0, locale)} ·{" "}
                  {t("quarantine.until", { date: date(i.expiresAtMs) })}
                </p>
              </div>
              <Button
                variant="secondary"
                className="shrink-0 px-3 py-1 text-xs"
                disabled={busy === i.id}
                onClick={() => void restore(i)}
              >
                {t("quarantine.restore")}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

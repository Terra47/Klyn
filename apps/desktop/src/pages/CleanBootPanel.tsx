import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type StartupItemDto as Item } from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { useToast } from "../components/ui/Toast";
import { formatBytes } from "../format";
import { cleanBootCandidates, snapshot, type Snapshot } from "../lib/cleanBoot";

const KEY = "klyn.cleanBoot";

function loadSaved(): string[] {
  try {
    const raw = localStorage.getItem(KEY);
    const v: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

function save(ids: string[]) {
  try {
    if (ids.length === 0) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, JSON.stringify(ids));
  } catch {
    // Sem armazenamento local, o desfazer em lote some; cada item ainda se reverte no seu botão.
  }
}

type Done = { before: Snapshot; disabled: Item[]; failed: number };

/**
 * Arranque limpo: lista, sem marcar nada, os itens do usuário que costumam abrir com o Windows e
 * não são da Microsoft. Desativa em lote o que a pessoa escolher e guarda a lista para desfazer.
 */
export function CleanBootPanel({ items, reload }: { items: Item[]; reload: () => Promise<void> }) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const toast = useToast();
  const [open, setOpen] = useState(false);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<Done | null>(null);
  const [saved, setSaved] = useState<string[]>(loadSaved);
  const candidates = useMemo(() => cleanBootCandidates(items), [items]);
  const before = useMemo(() => snapshot(items), [items]);
  const undoable = items.filter((i) => saved.includes(i.id) && !i.enabled);

  const apply = async () => {
    setBusy(true);
    const chosen = candidates.filter((i) => picked.has(i.id));
    const snap = before;
    const ok: Item[] = [];
    for (const i of chosen) {
      const r = await commands.setStartupItemEnabled(i.id, false);
      if (r.status === "ok" && r.data.status === "done") ok.push(i);
    }
    const ids = [...new Set([...saved, ...ok.map((i) => i.id)])];
    save(ids);
    setSaved(ids);
    setDone({ before: snap, disabled: ok, failed: chosen.length - ok.length });
    setPicked(new Set());
    setBusy(false);
    await reload();
  };

  const undo = async () => {
    setBusy(true);
    let n = 0;
    for (const i of undoable) {
      const r = await commands.setStartupItemEnabled(i.id, true);
      if (r.status === "ok" && r.data.status === "done") n += 1;
    }
    const left = saved.filter((id) => !undoable.some((i) => i.id === id));
    save(left);
    setSaved(left);
    setDone(null);
    setBusy(false);
    toast("success", t("cleanBoot.undone", { count: n }));
    await reload();
  };

  if (!open) {
    return (
      <div className="mt-4 flex flex-wrap items-center gap-3">
        <Button
          variant="secondary"
          onClick={() => setOpen(true)}
          disabled={candidates.length === 0}
        >
          {t("cleanBoot.open", { count: candidates.length })}
        </Button>
        {undoable.length > 0 && (
          <Button variant="ghost" onClick={() => void undo()} disabled={busy}>
            {t("cleanBoot.undo", { count: undoable.length })}
          </Button>
        )}
      </div>
    );
  }

  return (
    <section
      className="klyn-rise mt-4 border-t border-border pt-4"
      aria-labelledby="arranque-limpo"
    >
      <h3 id="arranque-limpo" className="text-lg font-semibold">
        {t("cleanBoot.title")}
      </h3>
      <p className="mt-1 max-w-2xl text-xs text-muted">{t("cleanBoot.intro")}</p>
      <p className="mt-3 text-sm tabular-nums">
        {t("cleanBoot.before", {
          count: before.running,
          memory: formatBytes(before.bytes, locale),
        })}
      </p>
      {done ? (
        <div className="mt-3 text-sm" aria-live="polite">
          <p>
            {t("cleanBoot.after", {
              count: done.disabled.length,
              memory: formatBytes(
                done.disabled.reduce((n, i) => n + (i.impact?.workingSetBytes ?? 0), 0),
                locale,
              ),
            })}
          </p>
          <p className="mt-1 text-xs text-muted">{t("cleanBoot.afterNote")}</p>
          {done.failed > 0 && (
            <p className="mt-1 text-xs">{t("cleanBoot.failed", { count: done.failed })}</p>
          )}
        </div>
      ) : (
        <>
          <ul className="mt-3 divide-y divide-border border-y border-border">
            {candidates.map((i) => (
              <li key={i.id} className="flex items-start gap-3 py-2">
                <Checkbox
                  label={i.name}
                  hideLabel
                  checked={picked.has(i.id)}
                  onCheckedChange={(v) =>
                    setPicked((prev) => {
                      const next = new Set(prev);
                      if (v) next.add(i.id);
                      else next.delete(i.id);
                      return next;
                    })
                  }
                />
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm">{i.name}</p>
                  <p className="truncate text-xs text-muted">{i.publisher ?? i.command}</p>
                </div>
                <span className="shrink-0 text-xs text-muted">
                  {i.impact
                    ? formatBytes(i.impact.workingSetBytes ?? 0, locale)
                    : t("startup.impactNone")}
                </span>
              </li>
            ))}
          </ul>
        </>
      )}
      <div className="mt-4 flex flex-wrap gap-3">
        {!done && (
          <Button onClick={() => void apply()} disabled={busy || picked.size === 0}>
            {t("cleanBoot.apply", { count: picked.size })}
          </Button>
        )}
        {undoable.length > 0 && (
          <Button variant="secondary" onClick={() => void undo()} disabled={busy}>
            {t("cleanBoot.undo", { count: undoable.length })}
          </Button>
        )}
        <Button
          variant="ghost"
          onClick={() => {
            setOpen(false);
            setDone(null);
          }}
        >
          {t("cleanBoot.close")}
        </Button>
      </div>
    </section>
  );
}

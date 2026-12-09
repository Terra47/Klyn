import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { Select } from "../components/ui/Select";
import { commands } from "../bindings";
import { useToast } from "../components/ui/Toast";
import { useFileCleanup } from "../lib/useFileCleanup";
import { MoveFilesDialog } from "./MoveFilesDialog";
import { formatBytes } from "../format";

export type Hit = {
  path: string;
  sizeBytes: number | null;
  modifiedMs?: number | null;
  kind: string;
  blocked?: string | null;
};

export function formatDate(ms: number | null | undefined, locale: string): string {
  if (ms == null) return "-";
  return new Date(ms).toLocaleDateString(locale, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

/** Lista de arquivos com marcação, soma do que será liberado e revisão antes de apagar. */
const ORDERS = ["size", "oldest", "newest", "name"] as const;
type Order = (typeof ORDERS)[number];

export function ordered(hits: Hit[], order: Order): Hit[] {
  const by = {
    size: (a: Hit, b: Hit) => (b.sizeBytes ?? 0) - (a.sizeBytes ?? 0),
    // Sem data de modificação, o arquivo vai para o fim nos dois sentidos.
    oldest: (a: Hit, b: Hit) => (a.modifiedMs ?? Infinity) - (b.modifiedMs ?? Infinity),
    newest: (a: Hit, b: Hit) => (b.modifiedMs ?? -Infinity) - (a.modifiedMs ?? -Infinity),
    name: (a: Hit, b: Hit) => a.path.toLowerCase().localeCompare(b.path.toLowerCase()),
  }[order];
  return [...hits].sort((a, b) => {
    const r = by(a, b);
    return Number.isNaN(r) ? 0 : r;
  });
}

export function FileHitList({
  hits: input,
  onCleaned,
  sortable,
}: {
  hits: Hit[];
  /** Chamado com os caminhos que saíram (limpos ou movidos), para quem usa a lista tirá-los dela. */
  onCleaned: (removed: string[]) => void;
  /** Mostra a escolha de ordem (tamanho, data, nome). */
  sortable?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const toast = useToast();
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [order, setOrder] = useState<Order>("size");
  const [moving, setMoving] = useState(false);
  const hits = useMemo(() => (sortable ? ordered(input, order) : input), [input, order, sortable]);
  const cleanup = useFileCleanup((removed) => {
    setSelected(new Set());
    onCleaned(removed);
  });
  const deletable = useMemo(() => hits.filter((h) => !h.blocked).map((h) => h.path), [hits]);
  const total = hits
    .filter((h) => selected.has(h.path))
    .reduce((n, h) => n + (h.sizeBytes ?? 0), 0);

  return (
    <div>
      <div className="flex flex-wrap items-center gap-3">
        <Button
          variant="secondary"
          onClick={() => setSelected(new Set(deletable))}
          disabled={deletable.length === 0}
        >
          {t("search.selectAll")}
        </Button>
        <Button
          variant="secondary"
          onClick={() => setSelected(new Set())}
          disabled={selected.size === 0}
        >
          {t("search.clear")}
        </Button>
        {sortable && (
          <div className="w-52">
            <Select
              label={t("search.order")}
              options={ORDERS.map((o) => ({
                value: o,
                label: t(`search.orders.${o}`),
              }))}
              value={order}
              onValueChange={(v) => setOrder(ORDERS.find((o) => o === v) ?? "size")}
            />
          </div>
        )}
        <Button variant="secondary" disabled={selected.size === 0} onClick={() => setMoving(true)}>
          {t("move.open")}
        </Button>
        <Button disabled={selected.size === 0} onClick={() => void cleanup.ask([...selected])}>
          {t("search.review", { count: selected.size, size: formatBytes(total, locale) })}
        </Button>
      </div>
      <ul className="mt-4 divide-y divide-border">
        {hits.map((h) => (
          <li key={h.path} className="flex items-start gap-3 py-2">
            <Checkbox
              label={h.path}
              hideLabel
              checked={selected.has(h.path)}
              disabled={!!h.blocked}
              onCheckedChange={(v) =>
                setSelected((prev) => {
                  const next = new Set(prev);
                  if (v) next.add(h.path);
                  else next.delete(h.path);
                  return next;
                })
              }
            />
            <div className="min-w-0 flex-1">
              <p className="selectable truncate text-sm" title={h.path}>
                {h.path}
              </p>
              <p className="text-xs text-muted">
                {t(`search.kind.${h.kind}`)} · {formatDate(h.modifiedMs, locale)}
                {h.blocked ? ` · ${t(`search.blocked.${h.blocked}`)}` : ""}
              </p>
            </div>
            <Button
              variant="ghost"
              className="shrink-0 px-2 py-1 text-xs"
              aria-label={t("search.openFolderAria", { path: h.path })}
              onClick={() =>
                void commands.openItemFolder(h.path).then((r) => {
                  if (r.status === "error") toast("failure", r.error);
                })
              }
            >
              {t("search.openFolder")}
            </Button>
            <span className="shrink-0 text-sm tabular-nums">
              {formatBytes(h.sizeBytes ?? 0, locale)}
            </span>
          </li>
        ))}
      </ul>
      {cleanup.dialog}
      {moving && (
        <MoveFilesDialog
          paths={[...selected]}
          totalBytes={total}
          onClose={() => setMoving(false)}
          onDone={(moved) => {
            setMoving(false);
            setSelected(new Set());
            onCleaned(moved);
          }}
        />
      )}
    </div>
  );
}

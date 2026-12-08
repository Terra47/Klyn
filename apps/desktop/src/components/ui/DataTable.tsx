import { ArrowDown, ArrowUp } from "lucide-react";
import { useMemo, useState } from "react";

export type Column<T> = {
  id: string;
  header: string;
  cell: (row: T) => React.ReactNode;
  /** Valor usado na ordenação. Sem ele, a coluna não ordena. */
  sortValue?: (row: T) => string | number;
  align?: "left" | "right";
};

type Props<T> = {
  columns: readonly Column<T>[];
  rows: readonly T[];
  rowKey: (row: T) => string;
  caption: string;
  /** Altura fixa da área rolável, em px. A tabela só desenha as linhas visíveis. */
  height?: number;
  rowHeight?: number;
  /** Ordenação inicial (só quando a tabela cuida dela). */
  initialSort?: Sort;
  /**
   * Ordenação controlada por quem usa a tabela. Com `presorted`, as linhas já chegam na ordem
   * (útil quando há grupos) e a tabela só mostra a seta e avisa em `onSortChange`.
   */
  sort?: Sort;
  onSortChange?: (sort: Sort) => void;
  presorted?: boolean;
  /** Classe extra por linha (por exemplo, para recuar as filhas de um grupo). */
  rowClassName?: (row: T) => string;
  /** Clique na linha ou botão direito sobre ela (cliques em botões da própria linha não contam). */
  onRowActivate?: (row: T) => void;
};

export type Sort = { id: string; dir: "asc" | "desc" } | null;

/** Tabela com ordenação e virtualização simples (linhas de altura fixa). */
export function DataTable<T>({
  columns,
  rows,
  rowKey,
  caption,
  height = 360,
  rowHeight = 36,
  initialSort = null,
  sort: controlled,
  onSortChange,
  presorted,
  rowClassName,
  onRowActivate,
}: Props<T>) {
  const [own, setOwn] = useState<Sort>(initialSort);
  const sort = controlled !== undefined ? controlled : own;
  const setSort = (next: Sort | ((s: Sort) => Sort)) => {
    const value = typeof next === "function" ? next(sort) : next;
    if (controlled === undefined) setOwn(value);
    onSortChange?.(value);
  };
  const [scrollTop, setScrollTop] = useState(0);

  const sorted = useMemo(() => {
    const col = columns.find((c) => c.id === sort?.id);
    if (presorted || !sort || !col?.sortValue) return rows;
    const get = col.sortValue;
    const factor = sort.dir === "asc" ? 1 : -1;
    return [...rows].sort((a, b) => {
      const [x, y] = [get(a), get(b)];
      return (x < y ? -1 : x > y ? 1 : 0) * factor;
    });
  }, [rows, columns, sort, presorted]);

  const overscan = 4;
  const first = Math.max(0, Math.floor(scrollTop / rowHeight) - overscan);
  const last = Math.min(sorted.length, Math.ceil((scrollTop + height) / rowHeight) + overscan);
  const visible = sorted.slice(first, last);

  function toggle(id: string) {
    setSort((s) =>
      s?.id !== id ? { id, dir: "asc" } : s.dir === "asc" ? { id, dir: "desc" } : null,
    );
  }

  return (
    <div
      className="overflow-auto rounded-lg border border-border bg-surface"
      style={{ height }}
      onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
      // Área rolável precisa ser alcançável pelo teclado.
      tabIndex={0}
      role="region"
      aria-label={caption}
    >
      <table
        className="w-full table-fixed border-collapse text-sm"
        aria-rowcount={sorted.length + 1}
      >
        <caption className="sr-only">{caption}</caption>
        <thead className="sticky top-0 z-10 bg-surface-2 text-left text-muted">
          <tr>
            {columns.map((c) => {
              const active = sort?.id === c.id;
              return (
                <th
                  key={c.id}
                  scope="col"
                  aria-sort={active ? (sort.dir === "asc" ? "ascending" : "descending") : undefined}
                  className={`px-3 py-2 font-medium ${c.align === "right" ? "text-right" : ""}`}
                >
                  {c.sortValue ? (
                    <button
                      type="button"
                      onClick={() => toggle(c.id)}
                      className="inline-flex items-center gap-1 hover:text-text"
                    >
                      {c.header}
                      {active &&
                        (sort.dir === "asc" ? (
                          <ArrowUp aria-hidden="true" size={14} />
                        ) : (
                          <ArrowDown aria-hidden="true" size={14} />
                        ))}
                    </button>
                  ) : (
                    c.header
                  )}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody>
          {first > 0 && (
            <tr aria-hidden="true" style={{ height: first * rowHeight }}>
              <td colSpan={columns.length} />
            </tr>
          )}
          {visible.map((row, i) => (
            <tr
              key={rowKey(row)}
              aria-rowindex={first + i + 2}
              className={`border-t border-border ${rowClassName?.(row) ?? ""}`}
              style={{ height: rowHeight }}
              onClick={
                onRowActivate
                  ? (e) => {
                      if (!(e.target as HTMLElement).closest("button, a, input"))
                        onRowActivate(row);
                    }
                  : undefined
              }
              onContextMenu={
                onRowActivate
                  ? (e) => {
                      e.preventDefault();
                      onRowActivate(row);
                    }
                  : undefined
              }
            >
              {columns.map((c) => (
                <td
                  key={c.id}
                  className={`truncate px-3 ${c.align === "right" ? "text-right tabular-nums" : ""}`}
                >
                  {c.cell(row)}
                </td>
              ))}
            </tr>
          ))}
          {last < sorted.length && (
            <tr aria-hidden="true" style={{ height: (sorted.length - last) * rowHeight }}>
              <td colSpan={columns.length} />
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}

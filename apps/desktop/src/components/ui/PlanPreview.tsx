import { Button } from "./Button";

export type PlanItem = { id: string; label: string; detail?: string };

type Props = {
  title: string;
  items: readonly PlanItem[];
  confirmLabel: string;
  cancelLabel: string;
  emptyText: string;
  onConfirm: () => void;
  onCancel: () => void;
};

/** Pré-visualização do plano: nada é aplicado antes de o usuário ver a lista e confirmar. */
export function PlanPreview(p: Props) {
  return (
    <section className="klyn-rise rounded-lg border border-border bg-surface p-6">
      <h2 className="text-lg font-semibold">{p.title}</h2>
      {p.items.length === 0 ? (
        <p className="mt-3 text-sm text-muted">{p.emptyText}</p>
      ) : (
        <ul className="mt-3 divide-y divide-border text-sm">
          {p.items.map((item) => (
            <li key={item.id} className="py-2">
              <p>{item.label}</p>
              {item.detail && <p className="text-xs text-muted">{item.detail}</p>}
            </li>
          ))}
        </ul>
      )}
      <div className="mt-6 flex justify-end gap-3">
        <Button variant="secondary" onClick={p.onCancel}>
          {p.cancelLabel}
        </Button>
        <Button onClick={p.onConfirm} disabled={p.items.length === 0}>
          {p.confirmLabel}
        </Button>
      </div>
    </section>
  );
}

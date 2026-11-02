import { formatNumber } from "../../format";

type Props = {
  label: string;
  /** null = indisponível; nunca é exibido como zero. */
  value: number | null;
  unit: string;
  /** Janela da medição, como texto já traduzido (ex.: "média de 1,0 s"). */
  window: string;
  source: string;
  sourceLabel: string;
  unavailableText: string;
  unavailableReason?: string;
  locale: string;
};

/** Valor + unidade + janela + fonte: o contrato de toda métrica do Klyn. */
export function MetricIndicator(p: Props) {
  return (
    <section aria-live="polite" className="rounded-lg border border-border bg-surface p-5">
      <h2 className="text-xs font-medium uppercase tracking-widest text-muted">{p.label}</h2>
      {p.value === null ? (
        <>
          <p className="mt-3 text-lg font-medium">{p.unavailableText}</p>
          <p className="mt-1 text-xs text-muted">
            {p.unavailableReason ? `${p.unavailableReason} · ` : ""}
            {p.sourceLabel}: {p.source}
          </p>
        </>
      ) : (
        <>
          <p className="mt-3 text-3xl font-semibold tabular-nums">
            {formatNumber(p.value, p.locale)}
            <span className="ml-1 text-lg text-muted">{p.unit}</span>
          </p>
          <p className="mt-1 text-xs text-muted">
            {p.window} · {p.sourceLabel}: {p.source}
          </p>
        </>
      )}
    </section>
  );
}

import { useTranslation } from "react-i18next";
import { PIECES, QUADRANTS, type QuadrantId } from "../brand/pieces";
import { formatNumber } from "../format";
import type { QuadrantValues } from "../lib/snapshot";
import { useSmoothedValues } from "../lib/smooth";
import { attentionOf } from "../lib/attention";

type Props = {
  values: QuadrantValues;
  /** Esconde o desenho do disco (a intro o entrega no mesmo lugar). Mantém o espaço, para a medição. */
  hidden?: boolean;
};

/**
 * O disco do Klyn como tela: as quatro peças do logo, cada uma é uma máquina.
 * O branco de cada peça cresce a partir do vértice interno e a ÁREA é proporcional ao uso
 * (escala = raiz do uso), então a leitura visual é honesta.
 */
export function Disc({ values: live, hidden }: Props) {
  const { t, i18n } = useTranslation();
  const smooth = useSmoothedValues(QUADRANTS.map(({ id }) => live[id]));
  const values = Object.fromEntries(
    QUADRANTS.map(({ id }, i) => [id, smooth[i] ?? null]),
  ) as QuadrantValues;
  const names: Record<QuadrantId, string> = {
    cpu: t("disc.cpu"),
    memory: t("disc.memory"),
    gpu: t("disc.gpu"),
    disk: t("disc.disk"),
  };
  const textOf = (v: number | null) =>
    v === null ? t("disc.unavailable") : `${formatNumber(v, i18n.language)} %`;
  const text = (id: QuadrantId) => textOf(values[id]);
  const attention = attentionOf(live);
  const summary = QUADRANTS.map(({ id }) => `${names[id]} ${textOf(live[id])}`).join(", ");

  const corner = (id: QuadrantId, cls: string) => (
    <div className={`flex flex-col gap-0.5 ${cls}`}>
      <span className="text-xs uppercase tracking-widest text-muted">{names[id]}</span>
      {values[id] === null ? (
        <span className="text-sm text-muted">{t("disc.unavailable")}</span>
      ) : (
        <span className="text-xl font-medium tabular-nums">{text(id)}</span>
      )}
      {attention.includes(id) && (
        <span className="w-fit border-b border-text text-xs">{t("disc.attention")}</span>
      )}
    </div>
  );

  return (
    <div className="grid grid-cols-[auto_minmax(0,26rem)_auto] grid-rows-[auto_1fr_auto] items-start gap-x-6">
      {corner("disk", "col-start-1 row-start-1")}
      {corner("cpu", "col-start-3 row-start-1 items-start")}
      {corner("gpu", "col-start-1 row-start-3 self-end")}
      {corner("memory", "col-start-3 row-start-3 self-end")}
      <svg
        id="klyn-disc"
        viewBox="4 4 56 56"
        role="img"
        aria-label={summary}
        className="col-start-2 row-span-3 row-start-1 aspect-square w-full"
        style={{ opacity: hidden ? 0 : 1 }}
      >
        {PIECES.map((p, i) => {
          const q = QUADRANTS.find((x) => x.piece === i);
          const v = q ? values[q.id] : null;
          const scale = v === null ? 0 : Math.sqrt(Math.min(100, Math.max(0, v)) / 100);
          return (
            <g key={p.d}>
              <path
                d={p.d}
                fill="var(--color-surface-2)"
                stroke={q && attention.includes(q.id) ? "var(--color-text)" : "var(--color-border)"}
                strokeWidth={q && attention.includes(q.id) ? 0.7 : 0.14}
                strokeDasharray={v === null ? "0.8 0.6" : undefined}
              />
              <path
                d={p.d}
                fill="var(--color-text)"
                style={{
                  transformBox: "view-box",
                  transformOrigin: `${p.apex[0]}px ${p.apex[1]}px`,
                  transform: `scale(${scale})`,
                }}
              />
            </g>
          );
        })}
      </svg>
    </div>
  );
}

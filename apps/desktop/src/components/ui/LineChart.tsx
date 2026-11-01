import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import { useEffect, useRef } from "react";

type Props = {
  /** Descrição para leitores de tela (o gráfico em si é canvas). */
  label: string;
  /** Instantes em segundos (Unix) e valores; mesmo tamanho. Valores null viram lacunas, nunca zero. */
  times: readonly number[];
  values: ReadonlyArray<number | null>;
  /** Unidade mostrada no eixo (ex.: "%"). */
  unit: string;
  /** Limites fixos do eixo Y (ex.: [0, 100] para porcentagem). */
  yRange?: [number, number];
  height?: number;
};

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

/** Gráfico de linha em tempo real (uPlot) com eixos e unidades. Segue o tema ativo. */
export function LineChart({ label, times, values, unit, yRange, height = 200 }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const plot = useRef<uPlot | null>(null);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const text = cssVar("--color-text-muted");
    const grid = cssVar("--color-border");
    const accent = cssVar("--color-accent");
    const axis = { stroke: text, grid: { stroke: grid, width: 1 }, ticks: { stroke: grid } };
    const chart = new uPlot(
      {
        width: el.clientWidth || 600,
        height,
        legend: { show: false },
        cursor: { drag: { x: false, y: false } },
        scales: { y: yRange ? { range: () => yRange } : {} },
        axes: [
          { ...axis },
          { ...axis, values: (_u, ticks) => ticks.map((v) => `${v}${unit}`), size: 56 },
        ],
        series: [{}, { stroke: accent, width: 2, spanGaps: false, points: { show: false } }],
      },
      [[...times], [...values]],
      el,
    );
    plot.current = chart;
    const ro = new ResizeObserver(() => chart.setSize({ width: el.clientWidth, height }));
    ro.observe(el);
    return () => {
      ro.disconnect();
      chart.destroy();
      plot.current = null;
    };
    // O gráfico é recriado só quando a forma muda; os dados entram pelo efeito abaixo.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [unit, height, yRange?.[0], yRange?.[1]]);

  useEffect(() => {
    plot.current?.setData([[...times], [...values]]);
  }, [times, values]);

  const last = values[values.length - 1];
  return (
    <figure className="m-0">
      <div ref={host} role="img" aria-label={label} className="w-full" />
      <figcaption className="sr-only">
        {label}: {last == null ? "—" : `${last}${unit}`}
      </figcaption>
    </figure>
  );
}

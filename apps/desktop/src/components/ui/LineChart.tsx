import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";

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
  /**
   * Janela deslizante em segundos (ex.: 120). O traço avança de forma contínua para a esquerda, com
   * o fim da janela andando junto com o relógio, e o rótulo do eixo é a hora local sem data.
   */
  windowSeconds?: number;
};

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

/** Gráfico de linha em tempo real (uPlot) com eixos e unidades. Segue o tema ativo. */
export function LineChart({
  label,
  times,
  values,
  unit,
  yRange,
  height = 200,
  windowSeconds,
}: Props) {
  const { i18n } = useTranslation();
  const locale = i18n.language;
  /** Instante (do relógio da página) em que chegou a última amostra, e o tempo dela. */
  const latest = useRef<{ at: number; time: number } | null>(null);
  const host = useRef<HTMLDivElement>(null);
  const plot = useRef<uPlot | null>(null);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const text = cssVar("--color-text-muted");
    const grid = cssVar("--color-border");
    const accent = cssVar("--color-accent");
    const axis = { stroke: text, grid: { stroke: grid, width: 1 }, ticks: { stroke: grid } };
    const clock = new Intl.DateTimeFormat(locale, {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hour12: false,
    });
    const chart = new uPlot(
      {
        width: el.clientWidth || 600,
        height,
        legend: { show: false },
        cursor: { drag: { x: false, y: false } },
        scales: {
          ...(windowSeconds ? { x: { time: false, auto: false } } : {}),
          y: yRange ? { range: () => yRange } : {},
        },
        axes: [
          windowSeconds
            ? {
                ...axis,
                size: 36,
                // Marcas fixas no relógio (5/10 s na janela curta, 30/60 s na longa, conforme a
                // largura): elas deslizam junto com o traço e nunca se sobrepõem.
                splits: (u: uPlot, _i: number, min: number, max: number) => {
                  const narrow = u.width < 320;
                  const step = windowSeconds <= 45 ? (narrow ? 10 : 5) : narrow ? 60 : 30;
                  const out: number[] = [];
                  for (let t = Math.ceil(min / step) * step; t <= max; t += step) out.push(t);
                  return out;
                },
                values: (_u: uPlot, ticks: number[]) =>
                  ticks.map((t) => clock.format(new Date(t * 1000))),
              }
            : { ...axis },
          { ...axis, values: (_u, ticks) => ticks.map((v) => `${v}${unit}`), size: 56 },
        ],
        series: [{}, { stroke: accent, width: 2, spanGaps: false, points: { show: false } }],
      },
      [[...times], [...values]],
      el,
    );
    plot.current = chart;
    // O fim da janela anda com o relógio, 1 s atrás da última amostra: a amostra nova sempre entra
    // por dentro da janela e a linha é interpolada até ela, sem salto.
    let raf = 0;
    let lastDraw = 0;
    const slide = (now: number) => {
      raf = requestAnimationFrame(slide);
      const l = latest.current;
      if (!windowSeconds || !l || now - lastDraw < 33) return;
      lastDraw = now;
      const end = l.time - 1 + Math.min(2, (performance.now() - l.at) / 1000);
      chart.setScale("x", { min: end - windowSeconds, max: end });
    };
    if (windowSeconds) raf = requestAnimationFrame(slide);
    const ro = new ResizeObserver(() => chart.setSize({ width: el.clientWidth, height }));
    ro.observe(el);
    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
      chart.destroy();
      plot.current = null;
    };
    // O gráfico é recriado só quando a forma muda; os dados entram pelo efeito abaixo.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [unit, height, yRange?.[0], yRange?.[1], windowSeconds, locale]);

  useEffect(() => {
    const t = times[times.length - 1];
    if (t !== undefined) latest.current = { at: performance.now(), time: t };
    const data: [number[], Array<number | null>] = [[...times], [...values]];
    if (windowSeconds) plot.current?.setData(data, false);
    else plot.current?.setData(data);
  }, [times, values, windowSeconds]);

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

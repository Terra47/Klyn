import { QUADRANTS } from "./pieces";

/**
 * Linha do tempo da intro (em segundos). Tudo aqui é conta pura, sem DOM, para poder testar.
 *
 * 1. Quatro traços finos saem do centro, cada um contorna uma peça e volta ao centro.
 * 2. As peças se enchem de branco e o traço some: está formado o logo.
 * 3. KLYN aparece, depois some.
 * 4. As peças encolhem até o uso REAL medido (o disco do Painel). Os valores vêm ao vivo.
 * 5. O disco desliza até o lugar do Painel e a interface acende.
 */
export const clamp = (x: number, a = 0, b = 1) => Math.min(b, Math.max(a, x));
export const prog = (t: number, a: number, b: number) => clamp((t - a) / (b - a));
export const easeOut3 = (u: number) => 1 - (1 - u) ** 3;
export const easeInOut3 = (u: number) => (u < 0.5 ? 4 * u * u * u : 1 - (-2 * u + 2) ** 3 / 2);

/** Instante em que o logo termina de se formar. */
export const LOGO_DONE = 2.1;
/** Menor instante para começar a encolher (o KLYN precisa ter aparecido). */
export const MIN_SHRINK = 3.0;
/** Na intro curta o relógio começa já com o logo formado. */
export const SHORT_START = 2.3;
export const SHORT_MIN_SHRINK = 2.7;
/** Quanto a intro espera, no máximo, pelas leituras reais antes de seguir. */
export const READINGS_TIMEOUT = 3.5;

const SHRINK_STAGGER = 0.3;
const SHRINK_DURATION = 0.6;
const SLIDE_DURATION = 0.8;
/** Do começo do encolher ao começo do deslize. */
export const SHRINK_TOTAL = SHRINK_STAGGER * (QUADRANTS.length - 1) + SHRINK_DURATION + 0.1;
/** Do começo do deslize ao fim da intro (a interface acende no meio). */
export const SLIDE_TOTAL = 1.15;

export type FrameInput = {
  t: number;
  /** Instante em que o encolher começa (já decidido pelo componente). */
  shrinkAt: number;
  /** Frações de uso (0 a 1) de cada quadrante, na ordem de QUADRANTS; null = sem leitura. */
  fractions: ReadonlyArray<number | null>;
  /** Intro curta: sem traços e sem o nome. */
  short: boolean;
};

export type PieceFrame = {
  /** 0 a 1: quanto do contorno já foi traçado. */
  stroke: number;
  /** Opacidade do traço. */
  strokeOpacity: number;
  /** Opacidade do branco que enche a peça (antes de encolher). */
  fillOpacity: number;
  /** Escala do preenchimento em torno do vértice: 1 = peça cheia, sqrt(uso) = valor real. */
  fillScale: number;
};

export type Frame = {
  pieces: PieceFrame[];
  wordOpacity: number;
  wordSpacing: number;
  /** 0 a 1: deslize do centro até o lugar do Painel. */
  slide: number;
  /** Opacidade do fundo da intro (1 = tela preta cobrindo o app). */
  backdrop: number;
  done: boolean;
};

export function frame({ t, shrinkAt, fractions, short }: FrameInput): Frame {
  const slideAt = shrinkAt + SHRINK_TOTAL;
  const pieces = QUADRANTS.map((_, k) => {
    const dotAt = 0.14 * k;
    const appear = easeOut3(prog(t, dotAt, dotAt + 0.4));
    const draw = easeInOut3(prog(t, 0.1 + 0.14 * k, 1.35 + 0.14 * k));
    const fade = 1 - easeOut3(prog(t, 1.8, 2.1));
    const fill = easeOut3(prog(t, 1.5 + 0.07 * k, 1.9 + 0.07 * k));
    const shrink = easeInOut3(
      prog(t, shrinkAt + SHRINK_STAGGER * k, shrinkAt + SHRINK_STAGGER * k + SHRINK_DURATION),
    );
    const f = fractions[k];
    const target = f == null ? 0 : Math.sqrt(clamp(f));
    return {
      stroke: draw,
      strokeOpacity: short ? 0 : fade * appear,
      fillOpacity: short ? 1 : fill,
      fillScale: 1 + (target - 1) * shrink,
    };
  });
  const wordIn = easeOut3(prog(t, 2.2, 2.9));
  const wordOut = 1 - easeOut3(prog(t, shrinkAt, shrinkAt + 0.4));
  const slide = easeInOut3(prog(t, slideAt, slideAt + SLIDE_DURATION));
  const end = slideAt + SLIDE_TOTAL;
  return {
    pieces,
    wordOpacity: short ? 0 : wordIn * wordOut,
    wordSpacing: 0.9 - 0.62 * easeOut3(prog(t, 2.2, 3.3)),
    slide,
    backdrop: 1 - easeOut3(prog(t, slideAt + 0.5, slideAt + 1.1)),
    done: t >= end,
  };
}

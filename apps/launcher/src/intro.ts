/**
 * Abertura do launcher: pontos, linhas que contornam as quatro peças do logo, peças que
 * se enchem de branco e o nome. Termina com o disco branco no mesmo lugar do disco real,
 * então a passagem para a tela não tem salto.
 */
import { MARK_PATHS } from "./disk";

const SVG_NS = "http://www.w3.org/2000/svg";

/** Centro aproximado de cada peça, onde nasce o ponto inicial. */
const CENTERS: [number, number][] = [
  [22, 28],
  [42, 20],
  [46, 41],
  [22, 45],
];

/** Duração total antes do desvanecer final, em ms. */
export const INTRO_MS = 2300;
const FADE_MS = 450;
const MAX_WAIT_MS = 2000;

export interface Intro {
  /** Resolve quando a abertura acabou (inclusive se foi pulada). */
  done: Promise<void>;
  /** Começa o desvanecer final agora. Chamado ao pular. */
  skip(): void;
}

function node<K extends keyof SVGElementTagNameMap>(
  tag: K,
  attrs: Record<string, string>,
): SVGElementTagNameMap[K] {
  const n = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
  return n;
}

/**
 * Monta e toca a abertura dentro de `cover` (um elemento já na página, preto).
 * `onReveal` é chamado quando o desvanecer final começa: é a hora de mostrar o disco real.
 * `ready` é a consulta ao feed: se ela ainda não terminou no fim da abertura, a tela espera
 * até {@link MAX_WAIT_MS} para que o disco real já nasça no estado certo.
 */
export function playIntro(
  cover: HTMLElement,
  onReveal: () => void,
  ready: Promise<unknown>,
): Intro {
  const svg = node("svg", {
    viewBox: "-14 -14 92 92",
    class: "intro-disk",
    "aria-hidden": "true",
  });
  const dots = CENTERS.map(([cx, cy]) =>
    node("circle", {
      cx: String(cx),
      cy: String(cy),
      r: "1.1",
      fill: "#fff",
      opacity: "0",
    }),
  );
  const outlines = MARK_PATHS.map((d) =>
    node("path", {
      d,
      pathLength: "1",
      fill: "#fff",
      "fill-opacity": "0",
      stroke: "#fff",
      "stroke-width": ".4",
      "stroke-linejoin": "round",
      "stroke-dasharray": "1 1",
      "stroke-dashoffset": "1",
    }),
  );
  svg.append(...dots, ...outlines);
  const word = document.createElement("div");
  word.className = "intro-word";
  word.textContent = "KLYN";
  cover.replaceChildren(svg, word);

  const running: Animation[] = [];
  const play = (
    target: Element,
    frames: Keyframe[],
    delay: number,
    duration: number,
    easing = "cubic-bezier(.6,0,.2,1)",
  ): void => {
    running.push(
      target.animate(frames, { delay, duration, easing, fill: "both" }),
    );
  };

  dots.forEach((dot, i) => {
    dot.style.transformBox = "fill-box";
    dot.style.transformOrigin = "center";
    play(
      dot,
      [
        { opacity: 0, transform: "scale(.2)" },
        { opacity: 1, transform: "scale(1)", offset: 0.45 },
        { opacity: 1, transform: "scale(1)", offset: 0.6 },
        { opacity: 0, transform: "scale(.6)" },
      ],
      100 + i * 110,
      1100,
      "ease-out",
    );
  });
  outlines.forEach((p, i) => {
    play(
      p,
      [{ strokeDashoffset: 1 }, { strokeDashoffset: 0 }],
      450 + i * 120,
      760,
    );
    play(
      p,
      [{ fillOpacity: 0 }, { fillOpacity: 1 }],
      1350 + i * 70,
      420,
      "ease-out",
    );
  });
  play(
    word,
    [
      { opacity: 0, letterSpacing: "0.4em" },
      { opacity: 1, letterSpacing: "0.62em" },
    ],
    1550,
    520,
    "ease-out",
  );

  let finished = false;
  let resolve!: () => void;
  const done = new Promise<void>((r) => (resolve = r));
  let timer = 0;

  const finish = (fast: boolean): void => {
    if (finished) return;
    finished = true;
    window.clearTimeout(timer);
    onReveal();
    if (fast) {
      // Pulada: as linhas viram o disco inteiro de uma vez e a cobertura some.
      for (const p of outlines) {
        p.getAnimations().forEach((a) => a.cancel());
        p.setAttribute("stroke-dashoffset", "0");
        p.setAttribute("fill-opacity", "1");
      }
      dots.forEach((d) => d.setAttribute("opacity", "0"));
    }
    const fade = cover.animate([{ opacity: 1 }, { opacity: 0 }], {
      duration: fast ? 220 : FADE_MS,
      easing: "ease-out",
      fill: "forwards",
    });
    fade.onfinish = () => {
      cover.remove();
      resolve();
    };
  };

  timer = window.setTimeout(() => {
    const limit = new Promise<void>((r) => window.setTimeout(r, MAX_WAIT_MS));
    void Promise.race([ready.catch(() => undefined), limit]).then(() =>
      finish(false),
    );
  }, INTRO_MS);
  return {
    done,
    skip: () => finish(true),
  };
}

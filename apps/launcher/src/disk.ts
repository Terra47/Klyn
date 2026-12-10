/** Escultura central: o disco do Klyn em quatro peças, animado conforme a fase do launcher. */

const SVG_NS = "http://www.w3.org/2000/svg";

const PIECES = [
  "M30 6A26 26 0 0 0 6.4 41L30 30Z",
  "M34 6A26 26 0 0 1 58 26L34 30Z",
  "M58 32A26 26 0 0 1 36 58L34 34Z",
  "M30 58A26 26 0 0 1 8 44.5L28 34Z",
];
const DIRECTIONS: [number, number][] = [
  [-0.7, -0.7],
  [0.7, -0.7],
  [0.7, 0.7],
  [-0.7, 0.7],
];

/** Marca pequena para a barra superior. */
export const MARK_PATHS = PIECES;

export type DiskPhase =
  | { kind: "intro" }
  | { kind: "loading" }
  | { kind: "ready" }
  | { kind: "update" }
  | { kind: "offline" }
  | { kind: "down"; fraction: number }
  | { kind: "busy" };

interface Target {
  explode: number[];
  fill: number[];
  ghost: number[];
  ring: number;
  base: number;
  offline: number;
  light: number;
}

/** Preenchimento do estado normal: 1 cobre a peça inteira, igual ao logo oficial chapado. */
const FULL = 1;

function targetFor(phase: DiskPhase, spin: number): Target {
  const base: Target = {
    explode: [0, 0, 0, 0],
    fill: [FULL, FULL, FULL, FULL],
    ghost: [0, 0, 0, 0],
    ring: 0,
    base: 0,
    offline: 0,
    light: 1,
  };
  switch (phase.kind) {
    case "update":
      return {
        ...base,
        explode: [0, 7, 0, 0],
        fill: [FULL, 0, FULL, FULL],
        ghost: [0, 1, 0, 0],
      };
    case "offline":
      return { ...base, offline: 1, light: 0.22 };
    case "loading":
      return { ...base, explode: [3, 3, 3, 3], light: 0.35 };
    case "down": {
      const f = Math.min(Math.max(phase.fraction, 0), 1);
      return {
        ...base,
        explode: [8, 8, 8, 8],
        fill: [f * FULL, f * FULL, f * FULL, f * FULL],
        light: 0.55 + f * 0.45,
      };
    }
    case "busy":
      return { ...base, explode: [2, 2, 2, 2], ring: spin, base: 1 };
    default:
      return base;
  }
}

function svg<K extends keyof SVGElementTagNameMap>(
  tag: K,
  attrs: Record<string, string>,
): SVGElementTagNameMap[K] {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  return node;
}

const DEFS = PIECES.map(
  (p, i) => `<clipPath id="kl-cp${i}"><path d="${p}"/></clipPath>`,
).join("");

const lerp = (a: number, b: number, k: number): number => a + (b - a) * k;

export interface Disk {
  set(phase: DiskPhase): void;
  /** Move as peças para o estado final sem animar (usado quando o movimento é reduzido). */
  snap(): void;
}

/** Monta o disco dentro de `host` (um elemento svg) e começa a animar. */
export function mountDisk(host: SVGSVGElement): Disk {
  host.setAttribute("viewBox", "-14 -14 92 92");
  const defs = svg("defs", {});
  defs.innerHTML = DEFS;
  host.append(defs);
  const ringBase = svg("circle", {
    cx: "32",
    cy: "32",
    r: "35",
    fill: "none",
    stroke: "#fff",
    "stroke-opacity": ".12",
    "stroke-width": ".25",
    opacity: "0",
  });
  const ringArc = svg("circle", {
    cx: "32",
    cy: "32",
    r: "35",
    fill: "none",
    stroke: "#fff",
    "stroke-width": ".5",
    transform: "rotate(-90 32 32)",
    opacity: "0",
    style: "filter:drop-shadow(0 0 1.2px #fff)",
  });
  const ringOff = svg("circle", {
    cx: "32",
    cy: "32",
    r: "35",
    fill: "none",
    stroke: "#777",
    "stroke-width": ".25",
    "stroke-dasharray": ".5 1.5",
    opacity: "0",
  });
  host.append(ringBase, ringArc, ringOff);

  const groups: SVGGElement[] = [];
  const hover = [0, 0, 0, 0];
  let hovered = -1;
  const fills: SVGCircleElement[] = [];
  const bodies: SVGPathElement[] = [];
  const ghosts: SVGPathElement[] = [];
  PIECES.forEach((d, i) => {
    const g = svg("g", {});
    const body = svg("path", { d, fill: "#1b1b1b" });
    const fill = svg("circle", {
      cx: "32",
      cy: "32",
      r: "0",
      fill: "#fff",
      "clip-path": `url(#kl-cp${i})`,
    });
    // Sem brilho nem sombra: o logo é chapado. Só o estado "atualização" usa contorno.
    const ghost = svg("path", {
      d,
      fill: "#fff",
      "fill-opacity": ".06",
      stroke: "#fff",
      "stroke-opacity": ".55",
      "stroke-width": ".35",
      opacity: "0",
    });
    g.append(body, fill, ghost);
    g.style.pointerEvents = "all";
    g.addEventListener("pointerenter", () => (hovered = i));
    g.addEventListener("pointerleave", () => (hovered = -1));
    host.append(g);
    groups.push(g);
    fills.push(fill);
    bodies.push(body);
    ghosts.push(ghost);
  });

  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
  const cur = {
    explode: [26, 26, 26, 26],
    fill: [0, 0, 0, 0],
    ghost: [0, 0, 0, 0],
    ring: 0,
    base: 0,
    offline: 0,
    light: 0,
  };
  let phase: DiskPhase = { kind: "loading" };
  let target = targetFor(phase, 0);
  let instant = false;
  const length = 2 * Math.PI * 35;

  function frame(now: number): void {
    // O anel de "ocupado" gira em ciclos de 1,6 s; o resto segue o alvo da fase.
    target = targetFor(phase, (now % 1600) / 1600);
    const quick = instant || reduced.matches;
    const k = quick ? 1 : 0.08;
    for (let i = 0; i < 4; i++) {
      cur.explode[i] = lerp(cur.explode[i] ?? 0, target.explode[i] ?? 0, k);
      cur.fill[i] = lerp(cur.fill[i] ?? 0, target.fill[i] ?? 0, k + 0.02);
      cur.ghost[i] = lerp(
        cur.ghost[i] ?? 0,
        target.ghost[i] ?? 0,
        quick ? 1 : 0.12,
      );
      const dir = DIRECTIONS[i] ?? [0, 0];
      // As peças se afastam um pouco sob o ponteiro, só quando o launcher está parado.
      const calm = phase.kind === "ready" || phase.kind === "update";
      hover[i] = lerp(hover[i] ?? 0, hovered === i && calm ? 2.2 : 0, 0.15);
      const e = (cur.explode[i] ?? 0) + (hover[i] ?? 0);
      groups[i]?.setAttribute(
        "transform",
        `translate(${(dir[0] * e).toFixed(2)} ${(dir[1] * e).toFixed(2)})`,
      );
      const f = cur.fill[i] ?? 0;
      fills[i]?.setAttribute("r", (f >= 0.995 ? 30 : f * 26).toFixed(2));
      fills[i]?.setAttribute("opacity", (cur.light * 0.92 + 0.08).toFixed(2));
      const gh = cur.ghost[i] ?? 0;
      ghosts[i]?.setAttribute("opacity", gh.toFixed(2));
      bodies[i]?.setAttribute("opacity", (1 - gh).toFixed(2));
    }
    cur.ring = phase.kind === "busy" ? target.ring : lerp(cur.ring, 0, 0.2);
    cur.base = lerp(cur.base, target.base, 0.1);
    cur.offline = lerp(cur.offline, target.offline, 0.1);
    cur.light = lerp(cur.light, target.light, quick ? 1 : 0.06);
    ringArc.setAttribute(
      "stroke-dasharray",
      `${(cur.ring * length).toFixed(1)} ${length}`,
    );
    ringArc.setAttribute("opacity", cur.ring > 0.003 ? "1" : "0");
    ringBase.setAttribute("opacity", cur.base.toFixed(2));
    ringOff.setAttribute("opacity", cur.offline.toFixed(2));
    instant = false;
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);

  return {
    set(next) {
      phase = next;
    },
    snap() {
      instant = true;
    },
  };
}

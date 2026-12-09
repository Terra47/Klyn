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

const FULL = 0.8;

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

const DEFS = `
<linearGradient id="kl-metal" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#3a3a3a"/><stop offset=".45" stop-color="#161616"/><stop offset="1" stop-color="#050505"/></linearGradient>
<linearGradient id="kl-edge" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".85"/><stop offset=".35" stop-color="#fff" stop-opacity=".12"/><stop offset="1" stop-color="#fff" stop-opacity=".3"/></linearGradient>
<radialGradient id="kl-emis" cx=".5" cy=".5" r=".75"><stop offset="0" stop-color="#fff"/><stop offset=".7" stop-color="#e6e6e6"/><stop offset="1" stop-color="#b9b9b9"/></radialGradient>
<linearGradient id="kl-gloss" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".42"/><stop offset=".5" stop-color="#fff" stop-opacity=".04"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>
<linearGradient id="kl-glass" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".16"/><stop offset="1" stop-color="#fff" stop-opacity=".02"/></linearGradient>
<filter id="kl-soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="1.6"/></filter>
${PIECES.map((p, i) => `<clipPath id="kl-cp${i}"><path d="${p}"/></clipPath>`).join("")}`;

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
  const fills: SVGCircleElement[] = [];
  const bodies: SVGPathElement[] = [];
  const glosses: SVGPathElement[] = [];
  const ghosts: SVGPathElement[] = [];
  PIECES.forEach((d, i) => {
    const g = svg("g", {});
    const shadow = svg("path", {
      d,
      fill: "#000",
      opacity: ".7",
      transform: "translate(1.3 2.1)",
      filter: "url(#kl-soft)",
    });
    const under = svg("path", {
      d,
      fill: "#070707",
      transform: "translate(.7 1.1)",
    });
    const body = svg("path", { d, fill: "url(#kl-metal)" });
    const fill = svg("circle", {
      cx: "32",
      cy: "32",
      r: "0",
      fill: "url(#kl-emis)",
      "clip-path": `url(#kl-cp${i})`,
    });
    const gloss = svg("path", { d, fill: "url(#kl-gloss)", opacity: ".5" });
    const ghost = svg("path", { d, fill: "url(#kl-glass)", opacity: "0" });
    const edge = svg("path", {
      d,
      fill: "none",
      stroke: "url(#kl-edge)",
      "stroke-width": ".3",
    });
    g.append(shadow, under, body, fill, gloss, ghost, edge);
    host.append(g);
    groups.push(g);
    fills.push(fill);
    bodies.push(body);
    glosses.push(gloss);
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
    const k = instant || reduced.matches ? 1 : 0.08;
    for (let i = 0; i < 4; i++) {
      cur.explode[i] = lerp(cur.explode[i] ?? 0, target.explode[i] ?? 0, k);
      cur.fill[i] = lerp(cur.fill[i] ?? 0, target.fill[i] ?? 0, k + 0.02);
      cur.ghost[i] = lerp(cur.ghost[i] ?? 0, target.ghost[i] ?? 0, 0.12);
      const dir = DIRECTIONS[i] ?? [0, 0];
      const e = cur.explode[i] ?? 0;
      groups[i]?.setAttribute(
        "transform",
        `translate(${(dir[0] * e).toFixed(2)} ${(dir[1] * e).toFixed(2)})`,
      );
      const f = cur.fill[i] ?? 0;
      fills[i]?.setAttribute("r", (f >= 0.995 ? 30 : f * 26).toFixed(2));
      fills[i]?.setAttribute("opacity", (cur.light * 0.92 + 0.08).toFixed(2));
      const gh = cur.ghost[i] ?? 0;
      ghosts[i]?.setAttribute("opacity", gh.toFixed(2));
      bodies[i]?.setAttribute("opacity", (1 - gh * 0.85).toFixed(2));
      glosses[i]?.setAttribute("opacity", (0.5 * (1 - gh)).toFixed(2));
    }
    cur.ring = phase.kind === "busy" ? target.ring : lerp(cur.ring, 0, 0.2);
    cur.base = lerp(cur.base, target.base, 0.1);
    cur.offline = lerp(cur.offline, target.offline, 0.1);
    cur.light = lerp(cur.light, target.light, 0.06);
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

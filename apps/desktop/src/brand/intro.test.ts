import { describe, expect, it } from "vitest";
import { frame, LOGO_DONE, MIN_SHRINK, SHRINK_TOTAL, SLIDE_TOTAL } from "./intro";

const base = { shrinkAt: MIN_SHRINK, fractions: [0.3, 0.3, 0.3, 0.3], short: false };

describe("intro frame", () => {
  it("começa vazia e sem encerrar", () => {
    const f = frame({ ...base, t: 0 });
    expect(f.done).toBe(false);
    expect(f.wordOpacity).toBe(0);
    expect(f.pieces.every((p) => p.fillOpacity === 0)).toBe(true);
  });
  it("logo formado: peças cheias, traço sumido", () => {
    const f = frame({ ...base, t: LOGO_DONE + 0.3 });
    expect(f.pieces.every((p) => p.fillOpacity === 1 && p.fillScale === 1)).toBe(true);
    expect(f.pieces.every((p) => p.strokeOpacity === 0)).toBe(true);
  });
  it("termina no valor real: escala = sqrt(uso)", () => {
    const f = frame({ ...base, fractions: [0.25, 0.64, 0.09, 1], t: MIN_SHRINK + SHRINK_TOTAL });
    expect(f.pieces.map((p) => +p.fillScale.toFixed(3))).toEqual([0.5, 0.8, 0.3, 1]);
  });
  it("sem leitura, a peça esvazia (nunca inventa valor)", () => {
    const f = frame({ ...base, fractions: [null, null, null, null], t: MIN_SHRINK + SHRINK_TOTAL });
    expect(f.pieces.every((p) => p.fillScale === 0)).toBe(true);
  });
  it("encerra depois do deslize", () => {
    expect(frame({ ...base, t: MIN_SHRINK + SHRINK_TOTAL + SLIDE_TOTAL + 0.01 }).done).toBe(true);
  });
  it("intro curta não desenha traço nem nome", () => {
    const f = frame({ ...base, short: true, t: 1 });
    expect(f.wordOpacity).toBe(0);
    expect(f.pieces.every((p) => p.strokeOpacity === 0 && p.fillOpacity === 1)).toBe(true);
  });
});

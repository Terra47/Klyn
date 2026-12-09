// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const css = readFileSync(new URL("../../../packages/brand/tokens.css", import.meta.url), "utf8");

function block(selector: string): string {
  const start = css.indexOf(selector);
  if (start < 0) throw new Error(`bloco ${selector} não encontrado`);
  return css.slice(css.indexOf("{", start) + 1, css.indexOf("}", start));
}

function tokens(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/--color-([\w-]+):\s*(#[0-9a-fA-F]{6})\s*;/g)) {
    const [, name, value] = m;
    if (name && value) out[name] = value;
  }
  return out;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

const dark = tokens(block(":root {"));
const light = { ...dark, ...tokens(block(':root[data-theme="light"]')) };

// Pares de texto/fundo que a interface usa. WCAG AA: 4.5:1 para texto normal.
const pairs: [string, string][] = [
  ["text", "bg"],
  ["text", "surface"],
  ["text", "surface-2"],
  ["text-muted", "bg"],
  ["text-muted", "surface"],
  ["text-muted", "surface-2"],
  ["accent-fg", "accent"],
  ["danger-fg", "danger"],
  ["accent", "bg"],
  ["accent", "surface"],
  ["danger", "surface"],
  ["success", "surface"],
  ["warning", "surface"],
];

describe.each([
  ["escuro", dark],
  ["claro", light],
])("contraste WCAG AA no tema %s", (_name, theme) => {
  it.each(pairs)("%s sobre %s", (fg, bg) => {
    const fgColor = theme[fg];
    const bgColor = theme[bg];
    if (!fgColor || !bgColor) throw new Error(`token ausente: ${fg} ou ${bg}`);
    expect(contrast(fgColor, bgColor)).toBeGreaterThanOrEqual(4.5);
  });
});

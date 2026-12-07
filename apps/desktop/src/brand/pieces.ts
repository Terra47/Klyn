/**
 * Geometria do símbolo do Klyn: um disco partido em quatro peças.
 * Fonte única: o logo, o disco do Painel e a intro usam exatamente estes caminhos,
 * por isso o logo "vira" a tela sem nenhuma troca de forma.
 * Coordenadas num quadro de 64 × 64; o disco tem raio ~26 e centro em (32, 32).
 */
export type Piece = {
  /** Caminho da peça. */
  d: string;
  /** Vértice interno da peça: o preenchimento por uso cresce a partir dele. */
  apex: readonly [number, number];
  /** Direção em que a peça se afasta do centro (usada nas animações). */
  dir: readonly [number, number];
  /** Contorno que parte do vértice, dá a volta na peça e volta a ele (traço da intro). */
  outline: string;
};

/** Ordem do desenho: superior esquerda, superior direita, inferior direita, inferior esquerda. */
export const PIECES: readonly Piece[] = [
  {
    d: "M30 6A26 26 0 0 0 6.4 41L30 30Z",
    apex: [30, 30],
    dir: [-1, -1],
    outline: "M30 30L30 6A26 26 0 0 0 6.4 41Z",
  },
  {
    d: "M34 6A26 26 0 0 1 58 26L34 30Z",
    apex: [34, 30],
    dir: [1, -1],
    outline: "M34 30L34 6A26 26 0 0 1 58 26Z",
  },
  {
    d: "M58 32A26 26 0 0 1 36 58L34 34Z",
    apex: [34, 34],
    dir: [1, 1],
    outline: "M34 34L58 32A26 26 0 0 1 36 58Z",
  },
  {
    d: "M30 58A26 26 0 0 1 8 44.5L28 34Z",
    apex: [28, 34],
    dir: [-1, 1],
    outline: "M28 34L30 58A26 26 0 0 1 8 44.5Z",
  },
] as const;

/**
 * As quatro medições do Painel, na ordem em que a intro e o disco as mostram.
 * Cada uma aponta para o índice da peça em PIECES.
 */
export const QUADRANTS = [
  { id: "cpu", piece: 1 },
  { id: "memory", piece: 2 },
  { id: "gpu", piece: 3 },
  { id: "disk", piece: 0 },
] as const;

export type QuadrantId = (typeof QUADRANTS)[number]["id"];

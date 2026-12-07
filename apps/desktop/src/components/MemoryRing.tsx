import { useSmoothedValues } from "../lib/smooth";

export type RingPiece = {
  key: string;
  label: string;
  bytes: number;
  tone: "solid" | "soft" | "line";
};

const R = 40;
const GAP_DEG = 5;

function point(deg: number): [number, number] {
  const a = ((deg - 90) * Math.PI) / 180;
  return [50 + R * Math.cos(a), 50 + R * Math.sin(a)];
}

/** Arco de a até b graus (sentido horário, 0 = topo). */
export function arcPath(a: number, b: number): string {
  const [x1, y1] = point(a);
  const [x2, y2] = point(b);
  return `M${x1.toFixed(2)} ${y1.toFixed(2)}A${R} ${R} 0 ${b - a > 180 ? 1 : 0} 1 ${x2.toFixed(2)} ${y2.toFixed(2)}`;
}

/**
 * Anel de peças separadas: cada peça é uma fatia real da RAM (proporcional aos bytes).
 * As folgas entre as peças ecoam o logo.
 */
export function MemoryRing({
  pieces,
  label,
  children,
}: {
  pieces: RingPiece[];
  label: string;
  children?: React.ReactNode;
}) {
  const smooth = useSmoothedValues(pieces.map((p) => p.bytes));
  const shown = pieces.map((p, i) => ({ ...p, bytes: smooth[i] ?? p.bytes }));
  const total = shown.reduce((s, p) => s + Math.max(0, p.bytes), 0);
  let cursor = 0;
  const arcs = shown
    .filter((p) => p.bytes > 0 && total > 0)
    .map((p) => {
      const span = (p.bytes / total) * 360;
      const gap = shown.length > 1 ? Math.min(GAP_DEG, span / 3) : 0;
      const start = cursor + gap / 2;
      const end = Math.max(start + 0.1, cursor + span - gap / 2);
      cursor += span;
      return { p, d: arcPath(start, Math.min(end, 359.9)) };
    });
  return (
    <div className="relative mx-auto aspect-square w-full max-w-[18rem]">
      <svg viewBox="0 0 100 100" role="img" aria-label={label} className="h-full w-full">
        <circle
          cx="50"
          cy="50"
          r={R}
          fill="none"
          stroke="var(--color-border)"
          strokeWidth="1"
          strokeDasharray="1 2"
        />
        {arcs.map(({ p, d }) => (
          <path
            key={p.key}
            d={d}
            fill="none"
            strokeWidth={p.tone === "line" ? 2 : 9}
            stroke={p.tone === "soft" ? "var(--color-text-muted)" : "var(--color-text)"}
            strokeOpacity={p.tone === "soft" ? 0.55 : 1}
            style={{ transition: "stroke-dasharray 0.4s ease" }}
          />
        ))}
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center text-center">
        {children}
      </div>
    </div>
  );
}

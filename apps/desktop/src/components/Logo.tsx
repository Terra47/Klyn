import { PIECES } from "../brand/pieces";

type LogoProps = {
  /** "mark": só o símbolo; "full": símbolo + nome; "wordmark": só o nome. */
  variant?: "wordmark" | "full" | "mark";
  className?: string;
};

/** Símbolo do Klyn: um disco partido em quatro peças. Monocromático: usa a cor do texto do tema. */
export function Mark({ size = 22 }: { size?: number }) {
  return (
    <svg viewBox="0 0 64 64" width={size} height={size} role="img" aria-label="Klyn">
      <g fill="currentColor">
        {PIECES.map((p) => (
          <path key={p.d} d={p.d} />
        ))}
      </g>
    </svg>
  );
}

export function Logo({ variant = "full", className }: LogoProps) {
  const word = (
    <span aria-hidden={variant === "full"} className="text-sm font-semibold tracking-[0.22em]">
      KLYN
    </span>
  );
  if (variant === "wordmark") {
    return <span className={`text-text ${className ?? ""}`}>{word}</span>;
  }
  return (
    <span className={`inline-flex items-center gap-3 text-text ${className ?? ""}`}>
      <Mark size={24} />
      {variant === "full" && word}
    </span>
  );
}

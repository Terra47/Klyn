type LogoProps = {
  /** "wordmark": só o nome (barra lateral); "full": K + nome; "mark": só o K, para espaços estreitos. */
  variant?: "wordmark" | "full" | "mark";
  className?: string;
};

/** Símbolo do Klyn: um K geométrico. Monocromático: usa a cor do texto do tema. */
export function Logo({ variant = "full", className }: LogoProps) {
  if (variant === "wordmark") {
    return (
      <span
        className={`text-sm font-semibold uppercase tracking-[0.25em] text-text ${className ?? ""}`}
      >
        Klyn
      </span>
    );
  }
  return (
    <span className={`inline-flex items-center gap-2 text-text ${className ?? ""}`}>
      <svg
        viewBox="0 0 24 24"
        width="22"
        height="22"
        role="img"
        aria-label="Klyn"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d="M6 4v16" />
        <path d="M18 4 8.5 12.5 18 20" />
      </svg>
      {variant === "full" && (
        <span aria-hidden="true" className="text-sm font-semibold uppercase tracking-[0.25em]">
          Klyn
        </span>
      )}
    </span>
  );
}

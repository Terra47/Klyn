type LogoProps = {
  /** "full" mostra o nome; "mark" só o K, para espaços estreitos. */
  variant?: "full" | "mark";
  className?: string;
};

/** Símbolo do Klyn: um K geométrico. Usa a cor de acento e do texto do tema. */
export function Logo({ variant = "full", className }: LogoProps) {
  return (
    <span className={`inline-flex items-center gap-2 ${className ?? ""}`}>
      <svg
        viewBox="0 0 24 24"
        width="22"
        height="22"
        role="img"
        aria-label="Klyn"
        fill="none"
        stroke="var(--color-accent)"
        strokeWidth="2.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d="M6 4v16" />
        <path d="M18 4 8.5 12.5 18 20" />
      </svg>
      {variant === "full" && (
        <span aria-hidden="true" className="text-base font-semibold tracking-tight">
          Klyn
        </span>
      )}
    </span>
  );
}

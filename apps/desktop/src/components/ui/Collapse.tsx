import { useEffect, useRef, type ReactNode } from "react";

/** Duração do abrir e fechar. Fixa de propósito: não depende de "Mostrar animações" do Windows. */
export const COLLAPSE_MS = 300;
const EASE = "cubic-bezier(0.65, 0, 0.35, 1)";

/**
 * Bloco que abre e fecha animando altura e opacidade. O conteúdo fica montado (para poder animar);
 * fechado, é escondido de leitores de tela e do teclado (inert). Ao abrir, se o fim do bloco
 * ficaria fora da janela, a tela rola suavemente até mostrá-lo; o que a pessoa lia não pula.
 */
export function Collapse({
  open,
  id,
  children,
  className = "",
}: {
  open: boolean;
  id?: string;
  children: ReactNode;
  className?: string;
}) {
  const box = useRef<HTMLDivElement>(null);
  const first = useRef(true);

  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    if (!open) return;
    const timer = window.setTimeout(
      () => box.current?.scrollIntoView({ block: "nearest", behavior: "smooth" }),
      COLLAPSE_MS * 0.6,
    );
    return () => window.clearTimeout(timer);
  }, [open]);

  return (
    <div
      ref={box}
      id={id}
      inert={!open}
      className={className}
      style={{
        display: "grid",
        gridTemplateRows: open ? "1fr" : "0fr",
        opacity: open ? 1 : 0,
        visibility: open ? "visible" : "hidden",
        transition: `grid-template-rows ${COLLAPSE_MS}ms ${EASE}, opacity ${COLLAPSE_MS}ms ${EASE}, visibility 0s linear ${open ? 0 : COLLAPSE_MS}ms`,
      }}
    >
      <div className="min-h-0 overflow-hidden">{children}</div>
    </div>
  );
}

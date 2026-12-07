import { ChevronDown } from "lucide-react";
import { useId, useState, type ReactNode } from "react";
import { Collapse } from "./Collapse";

/** Título de tela: uma frase grande e, no máximo, uma linha de apoio. */
export function PageTitle({ title, lead }: { title: string; lead?: string }) {
  return (
    <header className="mb-8">
      <h1 className="text-4xl font-medium tracking-tight">{title}</h1>
      {lead && <p className="mt-3 max-w-xl leading-relaxed text-muted">{lead}</p>}
    </header>
  );
}

/** Título de seção: pequeno, em caixa alta, só para separar blocos. */
export function SectionTitle({ id, children }: { id?: string; children: ReactNode }) {
  return (
    <h2 id={id} className="mb-3 text-xs font-medium uppercase tracking-widest text-muted">
      {children}
    </h2>
  );
}

/** Seção com régua em cima, no lugar de uma caixa. */
export function Section({
  title,
  children,
  className = "",
}: {
  title: string;
  children: ReactNode;
  className?: string;
}) {
  const id = useId();
  return (
    <section aria-labelledby={id} className={`border-t border-border pt-6 ${className}`}>
      <SectionTitle id={id}>{title}</SectionTitle>
      {children}
    </section>
  );
}

/** Linha de uma lista: rótulo à esquerda, valor à direita, apoio opcional embaixo. */
export function Row({
  label,
  hint,
  value,
  action,
}: {
  label: ReactNode;
  hint?: ReactNode;
  value?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-6 border-b border-border py-4 last:border-b-0">
      <div className="min-w-0">
        <div className="text-[0.95rem]">{label}</div>
        {hint && <div className="mt-0.5 text-sm text-muted">{hint}</div>}
      </div>
      <div className="flex shrink-0 items-center gap-4">
        {value !== undefined && <div className="text-lg font-medium tabular-nums">{value}</div>}
        {action}
      </div>
    </div>
  );
}

/** Aviso de algo que este computador não oferece: sempre com o motivo, nunca com número. */
export function UnavailableNote({
  title,
  reason,
  action,
}: {
  title: string;
  reason: string;
  action?: ReactNode;
}) {
  return (
    <div
      role="note"
      className="flex items-start justify-between gap-4 rounded-lg border border-dashed border-[#3a3a3a] px-4 py-3 text-sm"
    >
      <div className="min-w-0">
        <p className="font-medium">{title}</p>
        <p className="mt-0.5 leading-relaxed text-muted">{reason}</p>
      </div>
      {action}
    </div>
  );
}

/** Bloco que abre e fecha. Aqui ficam os detalhes técnicos (fonte da leitura, contadores). */
export function Disclosure({ label, children }: { label: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <div className="border-t border-border">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen((o) => !o)}
        className="flex w-full items-center justify-between gap-4 py-4 text-sm text-muted transition-colors hover:text-text"
      >
        {label}
        <ChevronDown
          aria-hidden
          size={16}
          style={{
            transform: open ? "rotate(180deg)" : "none",
            transition: "transform 300ms cubic-bezier(0.65, 0, 0.35, 1)",
          }}
        />
      </button>
      <Collapse open={open} id={id}>
        <div className="pb-4 text-sm text-muted">{children}</div>
      </Collapse>
    </div>
  );
}

import { useId, type SelectHTMLAttributes } from "react";

export type SelectOption = { value: string; label: string };

type Props = Omit<SelectHTMLAttributes<HTMLSelectElement>, "id"> & {
  label: string;
  options: readonly SelectOption[];
};

/** Seleção nativa: acessível por padrão (teclado, leitor de tela) e leve. */
export function Select({ label, options, className = "", ...props }: Props) {
  const id = useId();
  return (
    <div className="flex flex-col gap-2 text-sm">
      <label htmlFor={id} className="text-muted">
        {label}
      </label>
      <select
        id={id}
        className={`rounded-md border border-border bg-surface px-3 py-2 text-text ${className}`}
        {...props}
      >
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </div>
  );
}

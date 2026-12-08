import type { ReactNode } from "react";

export type SegmentOption<T extends string> = { value: T; label: string; icon?: ReactNode };

type Props<T extends string> = {
  label: string;
  options: readonly SegmentOption<T>[];
  value: T;
  onValueChange: (value: T) => void;
  /** Só ícones: o texto continua disponível a leitores de tela e como dica. */
  iconOnly?: boolean;
};

/** Escolha exclusiva em segmentos (padrão ARIA "radiogroup"), com setas do teclado. */
export function SegmentedControl<T extends string>({
  label,
  options,
  value,
  onValueChange,
  iconOnly,
}: Props<T>) {
  function onKeyDown(e: React.KeyboardEvent<HTMLDivElement>) {
    const step =
      e.key === "ArrowRight" || e.key === "ArrowDown"
        ? 1
        : e.key === "ArrowLeft" || e.key === "ArrowUp"
          ? -1
          : 0;
    if (!step) return;
    e.preventDefault();
    const index = options.findIndex((o) => o.value === value);
    const next = options[(index + step + options.length) % options.length];
    if (!next) return;
    onValueChange(next.value);
    const buttons = e.currentTarget.querySelectorAll<HTMLButtonElement>('[role="radio"]');
    buttons[options.indexOf(next)]?.focus();
  }

  return (
    <div
      role="radiogroup"
      aria-label={label}
      onKeyDown={onKeyDown}
      className="flex gap-1 rounded-md border border-border bg-surface p-1"
    >
      {options.map((o) => {
        const checked = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={checked}
            aria-label={iconOnly ? o.label : undefined}
            title={iconOnly ? o.label : undefined}
            tabIndex={checked ? 0 : -1}
            onClick={() => onValueChange(o.value)}
            className={`flex flex-1 items-center justify-center gap-2 whitespace-nowrap rounded-sm px-3 py-1.5 text-sm transition-colors ${
              checked ? "bg-surface-2 text-text" : "text-muted hover:text-text"
            }`}
          >
            {o.icon}
            {!iconOnly && o.label}
          </button>
        );
      })}
    </div>
  );
}

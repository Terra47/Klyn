import { Check, ChevronDown } from "lucide-react";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";

export type SelectOption = { value: string; label: string; hint?: string };

type Props = {
  label: string;
  options: readonly SelectOption[];
  value: string;
  onValueChange: (value: string) => void;
  disabled?: boolean;
  /** Oculta o rótulo visual (continua anunciado a leitores de tela). */
  hideLabel?: boolean;
  /** Ícone à esquerda do valor. */
  icon?: ReactNode;
  className?: string;
};

/** Seleção com visual e comportamento próprios (padrão ARIA "combobox + listbox"). */
export function Select({
  label,
  options,
  value,
  onValueChange,
  disabled,
  hideLabel,
  icon,
  className = "",
}: Props) {
  const id = useId();
  const labelId = `${id}-rotulo`;
  const listId = `${id}-lista`;
  const [open, setOpen] = useState(false);
  const [above, setAbove] = useState(false);
  const selectedIndex = Math.max(
    0,
    options.findIndex((o) => o.value === value),
  );
  const [active, setActive] = useState(selectedIndex);
  const root = useRef<HTMLDivElement>(null);
  const typed = useRef({ text: "", at: 0 });

  const selected = options[selectedIndex];

  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (root.current && !root.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", onDown);
    return () => document.removeEventListener("pointerdown", onDown);
  }, [open]);

  function openList() {
    // Abre para cima quando falta espaço embaixo (ex.: seletor no rodapé da barra lateral).
    const rect = root.current?.getBoundingClientRect();
    setAbove(rect ? window.innerHeight - rect.bottom < 260 && rect.top > 260 : false);
    setActive(selectedIndex);
    setOpen(true);
  }

  function choose(index: number) {
    const option = options[index];
    if (option) onValueChange(option.value);
    setOpen(false);
  }

  function onKeyDown(e: React.KeyboardEvent<HTMLButtonElement>) {
    if (disabled) return;
    const last = options.length - 1;
    switch (e.key) {
      case "ArrowDown":
      case "ArrowUp":
        e.preventDefault();
        if (!open) return openList();
        setActive((a) => Math.min(last, Math.max(0, a + (e.key === "ArrowDown" ? 1 : -1))));
        return;
      case "Home":
        if (open) {
          e.preventDefault();
          setActive(0);
        }
        return;
      case "End":
        if (open) {
          e.preventDefault();
          setActive(last);
        }
        return;
      case "Enter":
      case " ":
        e.preventDefault();
        if (open) choose(active);
        else openList();
        return;
      case "Escape":
        if (open) {
          e.preventDefault();
          setOpen(false);
        }
        return;
      case "Tab":
        setOpen(false);
        return;
    }
    // Busca por digitação: letras seguidas formam um prefixo por ~700 ms.
    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const now = Date.now();
      typed.current.text =
        (now - typed.current.at > 700 ? "" : typed.current.text) + e.key.toLowerCase();
      typed.current.at = now;
      const hit = options.findIndex((o) => o.label.toLowerCase().startsWith(typed.current.text));
      if (hit >= 0) {
        if (!open) setOpen(true);
        setActive(hit);
      }
    }
  }

  return (
    <div ref={root} className={`relative flex flex-col gap-2 text-sm ${className}`}>
      <span id={labelId} className={hideLabel ? "sr-only" : "text-muted"}>
        {label}
      </span>
      <button
        type="button"
        role="combobox"
        aria-labelledby={labelId}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={listId}
        aria-activedescendant={open ? `${id}-opcao-${active}` : undefined}
        disabled={disabled}
        onClick={() => (open ? setOpen(false) : openList())}
        onKeyDown={onKeyDown}
        className="flex w-full items-center gap-2 rounded-md border border-border bg-surface px-3 py-2 text-left text-text transition-colors hover:bg-surface-2 disabled:cursor-not-allowed disabled:opacity-50"
      >
        {icon && <span className="text-muted">{icon}</span>}
        <span className="flex-1 truncate">{selected?.label}</span>
        {selected?.hint && <span className="text-xs text-muted">{selected.hint}</span>}
        <ChevronDown
          aria-hidden="true"
          size={16}
          className={`text-muted transition-transform ${open ? "rotate-180" : ""}`}
        />
      </button>
      {open && (
        <ul
          id={listId}
          role="listbox"
          aria-labelledby={labelId}
          className={`absolute left-0 right-0 z-40 max-h-60 overflow-auto rounded-md border border-border bg-surface p-1 shadow-[var(--shadow-md)] ${above ? "bottom-full mb-1" : "top-full mt-1"}`}
        >
          {options.map((o, i) => (
            <li
              key={o.value}
              id={`${id}-opcao-${i}`}
              role="option"
              aria-selected={o.value === value}
              onPointerEnter={() => setActive(i)}
              onClick={() => choose(i)}
              className={`flex cursor-default items-center gap-2 rounded-sm px-3 py-2 ${i === active ? "bg-surface-2" : ""}`}
            >
              <span className="flex-1 truncate">{o.label}</span>
              {o.hint && <span className="text-xs text-muted">{o.hint}</span>}
              {o.value === value && <Check aria-hidden="true" size={14} />}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

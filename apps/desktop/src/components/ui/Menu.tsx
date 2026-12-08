import * as DropdownMenu from "@radix-ui/react-dropdown-menu";
import type { ReactNode } from "react";

export type MenuItem = {
  label: string;
  onSelect: () => void;
  danger?: boolean;
  disabled?: boolean;
};

type Props = {
  trigger: ReactNode;
  items: readonly MenuItem[];
  /** Texto fixo no topo do menu (por exemplo, o motivo de itens desativados). */
  note?: string;
  /** Controle de fora, para abrir o menu com clique na linha ou botão direito. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
};

export function Menu({ trigger, items, note, open, onOpenChange }: Props) {
  return (
    <DropdownMenu.Root open={open} onOpenChange={onOpenChange}>
      <DropdownMenu.Trigger asChild>{trigger}</DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          align="end"
          sideOffset={6}
          className="z-50 min-w-40 max-w-72 rounded-md border border-border bg-surface p-1 shadow-[var(--shadow-md)]"
        >
          {note && <p className="px-3 py-2 text-xs text-muted">{note}</p>}
          {items.map((item) => (
            <DropdownMenu.Item
              key={item.label}
              disabled={item.disabled}
              onSelect={item.onSelect}
              className={`cursor-default rounded-sm px-3 py-2 text-sm outline-none data-[disabled]:opacity-40 data-[highlighted]:bg-surface-2 ${item.danger ? "text-danger" : "text-text"}`}
            >
              {item.label}
            </DropdownMenu.Item>
          ))}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}

import * as RadixSwitch from "@radix-ui/react-switch";
import { useId } from "react";

type Props = {
  label: string;
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  disabled?: boolean;
  /** Oculta o texto (continua anunciado a leitores de tela). */
  hideLabel?: boolean;
};

export function Switch({ label, checked, onCheckedChange, disabled, hideLabel }: Props) {
  const id = useId();
  return (
    <div className="flex items-center gap-3 text-sm">
      <RadixSwitch.Root
        id={id}
        checked={checked}
        onCheckedChange={onCheckedChange}
        disabled={disabled}
        className="relative h-5 w-9 rounded-full border border-border bg-surface-2 transition-colors data-[state=checked]:border-accent data-[state=checked]:bg-accent disabled:opacity-50"
      >
        <RadixSwitch.Thumb className="block h-4 w-4 translate-x-0.5 rounded-full bg-text transition-transform data-[state=checked]:translate-x-[18px] data-[state=checked]:bg-accent-fg" />
      </RadixSwitch.Root>
      <label htmlFor={id} className={hideLabel ? "sr-only" : undefined}>
        {label}
      </label>
    </div>
  );
}

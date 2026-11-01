import { Search } from "lucide-react";
import { forwardRef, type InputHTMLAttributes } from "react";

export const SearchField = forwardRef<
  HTMLInputElement,
  Omit<InputHTMLAttributes<HTMLInputElement>, "type"> & { label: string }
>(function SearchField({ label, className = "", ...props }, ref) {
  return (
    <div className={`relative ${className}`}>
      <Search
        aria-hidden="true"
        size={16}
        className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted"
      />
      <input
        ref={ref}
        type="search"
        aria-label={label}
        placeholder={label}
        className="w-full rounded-md border border-border bg-surface py-2 pl-9 pr-3 text-sm text-text placeholder:text-muted"
        {...props}
      />
    </div>
  );
});

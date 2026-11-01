import { forwardRef, useId, type InputHTMLAttributes } from "react";

export type TextFieldProps = Omit<InputHTMLAttributes<HTMLInputElement>, "id"> & {
  label: string;
  /** Mensagem de erro; liga o campo a ela para leitores de tela. */
  error?: string;
};

export const TextField = forwardRef<HTMLInputElement, TextFieldProps>(function TextField(
  { label, error, className = "", ...props },
  ref,
) {
  const id = useId();
  const errorId = `${id}-erro`;
  return (
    <div className="flex flex-col gap-2 text-sm">
      <label htmlFor={id} className="text-muted">
        {label}
      </label>
      <input
        ref={ref}
        id={id}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? errorId : undefined}
        className={`rounded-md border bg-surface px-3 py-2 text-text placeholder:text-muted ${error ? "border-danger" : "border-border"} ${className}`}
        {...props}
      />
      {error && (
        <p id={errorId} className="text-danger">
          {error}
        </p>
      )}
    </div>
  );
});

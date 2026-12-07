import { CheckCircle2, CircleAlert, TriangleAlert, X } from "lucide-react";
import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

/** Resultado honesto: "parcial" existe para não chamar de sucesso o que só funcionou em parte. */
export type ToastKind = "success" | "partial" | "failure";
type ToastItem = { id: number; kind: ToastKind; message: string };

const ToastContext = createContext<((kind: ToastKind, message: string) => void) | null>(null);

export function useToast() {
  const push = useContext(ToastContext);
  if (!push) throw new Error("useToast fora do ToastProvider");
  return push;
}

const style: Record<ToastKind, { icon: typeof CheckCircle2; color: string }> = {
  success: { icon: CheckCircle2, color: "text-success" },
  partial: { icon: TriangleAlert, color: "text-warning" },
  failure: { icon: CircleAlert, color: "text-danger" },
};

export function ToastProvider({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const [items, setItems] = useState<ToastItem[]>([]);

  const dismiss = useCallback((id: number) => setItems((l) => l.filter((x) => x.id !== id)), []);
  const push = useCallback(
    (kind: ToastKind, message: string) => {
      const id = Date.now() + Math.random();
      setItems((l) => [...l, { id, kind, message }]);
      // Falhas e resultados parciais ficam até o usuário fechar.
      if (kind === "success") setTimeout(() => dismiss(id), 5000);
    },
    [dismiss],
  );
  const value = useMemo(() => push, [push]);

  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className="fixed bottom-4 right-4 z-50 flex w-80 flex-col gap-2">
        {items.map(({ id, kind, message }) => {
          const { icon: Icon, color } = style[kind];
          return (
            <div
              key={id}
              role={kind === "failure" ? "alert" : "status"}
              className="klyn-rise flex items-start gap-3 rounded-md border border-border bg-surface p-3 text-sm shadow-[var(--shadow-md)]"
            >
              <Icon aria-hidden="true" size={18} className={`mt-0.5 shrink-0 ${color}`} />
              <p className="flex-1">{message}</p>
              <button
                type="button"
                aria-label={t("common.close")}
                onClick={() => dismiss(id)}
                className="text-muted hover:text-text"
              >
                <X aria-hidden="true" size={16} />
              </button>
            </div>
          );
        })}
      </div>
    </ToastContext.Provider>
  );
}

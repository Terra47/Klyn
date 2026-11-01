import { AlertTriangle, Ban, Inbox, Loader2 } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

function StateBox({
  icon: Icon,
  title,
  detail,
  role,
  spin,
  children,
}: {
  icon: LucideIcon;
  title: string;
  detail?: string;
  role?: "status" | "alert";
  spin?: boolean;
  children?: ReactNode;
}) {
  return (
    <div
      role={role}
      className="flex flex-col items-center gap-2 rounded-lg border border-dashed border-border p-8 text-center"
    >
      <Icon aria-hidden="true" size={22} className={`text-muted ${spin ? "animate-spin" : ""}`} />
      <p className="font-medium">{title}</p>
      {detail && <p className="max-w-md text-sm text-muted">{detail}</p>}
      {children}
    </div>
  );
}

export const EmptyState = (p: { title: string; detail?: string; children?: ReactNode }) => (
  <StateBox icon={Inbox} {...p} />
);

export const LoadingState = (p: { title: string }) => (
  <StateBox icon={Loader2} role="status" spin {...p} />
);

export const ErrorState = (p: { title: string; detail?: string; children?: ReactNode }) => (
  <StateBox icon={AlertTriangle} role="alert" {...p} />
);

/** Dado que este computador não oferece. Sempre explica o motivo; nunca mostra número. */
export const UnavailableState = (p: { title: string; reason: string }) => (
  <StateBox icon={Ban} title={p.title} detail={p.reason} />
);

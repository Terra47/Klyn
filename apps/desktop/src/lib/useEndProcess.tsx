import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { commands, type EndReviewDto_Deserialize as EndReview } from "../bindings";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { useToast } from "../components/ui/Toast";

/**
 * Fluxo único de "Encerrar processo", usado pelo Desempenho e pela Memória:
 * 1) a política do núcleo analisa o PID; 2) o usuário confirma (comum ou reforçada) ou vê a recusa;
 * 3) o núcleo confere o programa de novo na hora de encerrar. `onDone` recarrega a lista da tela.
 */
export function useEndProcess(onDone: () => void): {
  ask: (pid: number) => Promise<void>;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const toast = useToast();
  const [pending, setPending] = useState<EndReview | null>(null);
  const [open, setOpen] = useState(false);

  function reasonText(code: string | null | undefined): string {
    if (!code) return "";
    return t(`performance.reasons.${code}`, { defaultValue: code });
  }

  async function ask(pid: number) {
    const result = await commands.reviewEndProcess(pid);
    if (result.status === "error") {
      toast("failure", `${t("performance.endFailed")} · ${result.error}`);
      return;
    }
    const review = result.data as EndReview;
    if (review.verdict === "deny") {
      toast(
        "failure",
        t("performance.refused", { name: review.name, reason: reasonText(review.reason) }),
      );
      return;
    }
    setPending(review);
    setOpen(true);
  }

  async function confirm() {
    if (!pending) return;
    const result = await commands.endProcess(pending.pid, pending.verdict === "confirm");
    if (result.status === "error") {
      toast("failure", `${t("performance.endFailed")} · ${result.error}`);
      return;
    }
    const o = result.data;
    if (o.status === "succeeded") {
      toast("success", t("performance.ended", { name: pending.name }));
    } else {
      const why = o.failure
        ? t(`performance.failures.${o.failure}`, { defaultValue: o.failure })
        : "";
      toast("failure", `${t("performance.notEnded", { name: pending.name })} ${why}`.trim());
    }
    if (!o.journaled) toast("partial", t("performance.notJournaled"));
    onDone();
  }

  const dialog = (
    <ConfirmDialog
      open={open}
      onOpenChange={setOpen}
      danger
      title={t("performance.confirmTitle", { name: pending?.name ?? "" })}
      description={
        pending?.verdict === "confirm"
          ? t("performance.confirmStrong", { reason: reasonText(pending.reason) })
          : t("performance.confirmBody")
      }
      confirmLabel={
        pending?.verdict === "confirm" ? t("performance.endAnyway") : t("performance.end")
      }
      cancelLabel={t("performance.cancel")}
      onConfirm={() => void confirm()}
    >
      <p className="mt-3 text-xs text-muted">
        {t("performance.confirmDetail", { pid: pending?.pid ?? 0 })}
      </p>
    </ConfirmDialog>
  );

  return { ask, dialog };
}

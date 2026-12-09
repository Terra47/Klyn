import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { PlanPreview } from "../components/ui/PlanPreview";
import { useToast } from "../components/ui/Toast";

/** Código da limpeza de arquivos escolhidos pela pessoa (pesquisa e varredura). */
export const USER_FILES = "user_files";

/**
 * Fluxo único para apagar arquivos escolhidos: pré-visualização com cada caminho, confirmação e
 * resultado. O destino (quarentena, Lixeira ou exclusão permanente) vem das Configurações.
 * `ask(paths)` abre a pré-visualização; `dialog` precisa ser renderizado pela página.
 * `onDone` recebe os caminhos que de fato saíram do lugar, para a tela tirá-los da lista sem varrer de novo.
 */
export function useFileCleanup(onDone: (removed: string[]) => void): {
  ask: (paths: string[]) => Promise<void>;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const toast = useToast();
  const [destination, setDestination] = useState("quarantine");
  const [review, setReview] = useState<{ paths: string[]; rows: string[] } | null>(null);

  useEffect(() => {
    void commands.getCleanupDestination().then((r) => {
      if (r.status === "ok") setDestination(r.data);
    });
  }, []);

  const ask = useCallback(
    async (paths: string[]) => {
      const r = await commands.cleanupReview(USER_FILES, paths);
      if (r.status === "error") {
        toast("failure", t("storage.cleanup.runFailed", { reason: r.error }));
        return;
      }
      const ok = r.data.filter((i) => i.allowed).map((i) => i.path);
      if (ok.length === 0) {
        toast("failure", t("fileCleanup.nothingAllowed"));
        return;
      }
      setReview({ paths: ok, rows: ok });
    },
    [t, toast],
  );

  const confirm = async () => {
    if (!review) return;
    const { paths } = review;
    setReview(null);
    const r = await commands.cleanupRun(USER_FILES, paths, null);
    if (r.status === "error") {
      toast("failure", t("storage.cleanup.runFailed", { reason: r.error }));
      return;
    }
    const removedItems = r.data.items.filter(
      (i) => i.status === "quarantined" || i.status === "deleted" || i.status === "recycled",
    );
    const ok = removedItems.length;
    const bad = r.data.items.length - ok;
    toast(
      bad === 0 ? "success" : ok === 0 ? "failure" : "partial",
      t(`storage.cleanup.result.${destination}`, { ok, bad }) +
        (r.data.journaled ? "" : ` ${t("storage.cleanup.notJournaled")}`),
    );
    onDone(removedItems.map((i) => i.path));
  };

  const permanent = destination === "permanent";
  const dialog = review ? (
    <PlanPreview
      title={t(`storage.cleanup.planTitle.${destination}`)}
      items={review.rows.map((p) => ({
        id: p,
        label: p,
        detail: t(`storage.cleanup.allowed.${destination}`),
      }))}
      confirmLabel={t(permanent ? "storage.cleanup.confirmPermanent" : "storage.cleanup.confirm")}
      cancelLabel={t("storage.cleanup.cancel")}
      emptyText={t("storage.cleanup.noItems")}
      onConfirm={() => void confirm()}
      onCancel={() => setReview(null)}
    />
  ) : null;

  return { ask, dialog };
}

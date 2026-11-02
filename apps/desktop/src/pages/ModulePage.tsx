import { useTranslation } from "react-i18next";
import type { ModuleId } from "../modules";
import { MODULES } from "../modules";

/** Tela de módulo ainda sem dados: diz com honestidade que não está pronto e não mostra números. */
export function ModulePage({ id }: { id: ModuleId }) {
  const { t } = useTranslation();
  const phase = MODULES.find((m) => m.id === id)?.phase;
  return (
    <section className="flex flex-col gap-2">
      <h1 className="text-2xl font-semibold tracking-tight">{t(`modules.${id}.name`)}</h1>
      <p className="text-muted">{t(`modules.${id}.description`)}</p>
      <p className="mt-4 rounded-lg border border-dashed border-border p-6 text-sm text-muted">
        {t("modules.notReady", { phase })}
      </p>
    </section>
  );
}

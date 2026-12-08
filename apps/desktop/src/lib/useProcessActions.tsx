import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type FocusConfigDto,
  type ProcessActionKind,
  type ProcessDto_Deserialize as Process,
} from "../bindings";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { useToast } from "../components/ui/Toast";
import { exeKey } from "./processes";

export type FocusList = "focusApps" | "secondaryApps";

/** Qual lista do Modo Foco já tem este programa (ou nenhuma). */
export function focusListOf(cfg: FocusConfigDto | undefined, name: string): FocusList | null {
  if (!cfg) return null;
  const k = exeKey(name);
  if (cfg.focusApps.some((n) => exeKey(n) === k)) return "focusApps";
  if (cfg.secondaryApps.some((n) => exeKey(n) === k)) return "secondaryApps";
  return null;
}

/**
 * Ações do menu de um processo (Modo de Eficiência, congelar/retomar, abrir o local, listas do
 * Modo Foco). O núcleo confere de novo a política e o dono do PID; aqui só pedimos e mostramos o
 * resultado. "Congelar" exige confirmação.
 */
export function useProcessActions(
  focusConfig: FocusConfigDto | undefined,
  onFocusConfig: (cfg: FocusConfigDto) => void,
  onDone: () => void,
): {
  run: (action: ProcessActionKind, p: Process) => void;
  toggleFocusList: (list: FocusList, p: Process) => void;
  dialog: ReactNode;
} {
  const { t } = useTranslation();
  const toast = useToast();
  const [freezing, setFreezing] = useState<Process | null>(null);

  function why(code: string): string {
    return t(`performance.actions.errors.${code}`, { defaultValue: code });
  }

  async function exec(action: ProcessActionKind, p: Process, confirmed: boolean) {
    const r = await commands.processAction(p.pid, p.name, action, confirmed);
    if (r.status === "error") {
      toast("failure", `${t("performance.actions.failed", { name: p.name })} ${why(r.error)}`);
    } else if (action !== "openLocation") {
      toast("success", t(`performance.actions.done.${action}`, { name: p.name }));
    }
    onDone();
  }

  function run(action: ProcessActionKind, p: Process) {
    if (action === "freeze") setFreezing(p);
    else void exec(action, p, false);
  }

  function toggleFocusList(list: FocusList, p: Process) {
    if (!focusConfig) return;
    const k = exeKey(p.name);
    const current = focusListOf(focusConfig, p.name);
    const next: FocusConfigDto = {
      ...focusConfig,
      focusApps: focusConfig.focusApps.filter((n) => exeKey(n) !== k),
      secondaryApps: focusConfig.secondaryApps.filter((n) => exeKey(n) !== k),
    };
    if (current !== list) next[list] = [...next[list], k];
    void commands.focusSetConfig(next).then((r) => {
      if (r.status === "ok") {
        onFocusConfig(r.data.config);
        toast(
          "success",
          t(
            current === list
              ? "performance.actions.focusRemoved"
              : "performance.actions.focusAdded",
            {
              name: p.name,
            },
          ),
        );
      } else {
        toast("failure", r.error);
      }
    });
  }

  const dialog = (
    <ConfirmDialog
      open={freezing !== null}
      onOpenChange={(o) => {
        if (!o) setFreezing(null);
      }}
      title={t("performance.actions.freezeTitle", { name: freezing?.name ?? "" })}
      description={t("performance.actions.freezeBody")}
      confirmLabel={t("performance.actions.freeze")}
      cancelLabel={t("performance.cancel")}
      onConfirm={() => {
        if (freezing) void exec("freeze", freezing, true);
        setFreezing(null);
      }}
    />
  );

  return { run, toggleFocusList, dialog };
}

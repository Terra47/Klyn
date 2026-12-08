import { MoreHorizontal } from "lucide-react";
import { useTranslation } from "react-i18next";
import type {
  FocusConfigDto,
  ProcessActionKind,
  ProcessDto_Deserialize as Process,
} from "../bindings";
import { focusListOf, type FocusList } from "../lib/useProcessActions";
import { Menu, type MenuItem } from "./ui/Menu";

type Props = {
  p: Process;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  focusConfig: FocusConfigDto | undefined;
  onAction: (action: ProcessActionKind, p: Process) => void;
  onFocusList: (list: FocusList, p: Process) => void;
  onEnd: (p: Process) => void;
};

/** Menu de ações de um processo. Processo protegido: todas as ações ficam desativadas, com o motivo. */
export function ProcessMenu({
  p,
  open,
  onOpenChange,
  focusConfig,
  onAction,
  onFocusList,
  onEnd,
}: Props) {
  const { t } = useTranslation();
  const off = p.protected;
  const inList = focusListOf(focusConfig, p.name);
  const noFocus = !focusConfig;

  const focusItems: MenuItem[] = inList
    ? [
        {
          label: t(`performance.actions.focusRemove.${inList}`),
          disabled: off || noFocus,
          onSelect: () => onFocusList(inList, p),
        },
      ]
    : (["focusApps", "secondaryApps"] as const).map((list) => ({
        label: t(`performance.actions.focusAdd.${list}`),
        disabled: off || noFocus,
        onSelect: () => onFocusList(list, p),
      }));

  const items: MenuItem[] = [
    {
      label: t(
        p.efficiency ? "performance.actions.efficiencyOff" : "performance.actions.efficiencyOn",
      ),
      disabled: off,
      onSelect: () => onAction(p.efficiency ? "efficiencyOff" : "efficiencyOn", p),
    },
    {
      label: t(p.frozen ? "performance.actions.resume" : "performance.actions.freeze"),
      disabled: off,
      onSelect: () => onAction(p.frozen ? "resume" : "freeze", p),
    },
    ...focusItems,
    {
      label: t("performance.actions.openLocation"),
      disabled: off || !p.path,
      onSelect: () => onAction("openLocation", p),
    },
    {
      label: t("performance.end"),
      danger: true,
      disabled: off,
      onSelect: () => onEnd(p),
    },
  ];

  return (
    <Menu
      open={open}
      onOpenChange={onOpenChange}
      note={off ? t("performance.protectedWhy") : undefined}
      items={items}
      trigger={
        <button
          type="button"
          className="rounded-sm p-1 text-muted hover:text-text"
          aria-label={t("performance.actions.menuAria", { name: p.name, pid: p.pid })}
        >
          <MoreHorizontal aria-hidden="true" size={16} />
        </button>
      }
    />
  );
}

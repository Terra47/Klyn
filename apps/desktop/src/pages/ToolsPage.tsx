import { BatteryPanel } from "./BatteryPanel";
import { DiskHealthPanel } from "./DiskHealthPanel";
import { EventsPanel } from "./EventsPanel";
import { HardwarePanel } from "./HardwarePanel";
import { RepairPanel } from "./RepairPanel";
import { ReportPanel } from "./ReportPanel";
import { useTranslation } from "react-i18next";

/** Ferramentas e diagnósticos. Cada seção é uma ferramenta explícita: nada roda sozinho. */
export function ToolsPage() {
  const { t } = useTranslation();
  return (
    <section className="flex flex-col gap-6">
      <header>
        <h1 className="text-2xl font-semibold tracking-tight">{t("modules.tools.name")}</h1>
        <p className="mt-1 text-muted">{t("tools.intro")}</p>
      </header>
      <HardwarePanel />
      <DiskHealthPanel />
      <BatteryPanel />
      <EventsPanel />
      <RepairPanel />
      <ReportPanel />
    </section>
  );
}

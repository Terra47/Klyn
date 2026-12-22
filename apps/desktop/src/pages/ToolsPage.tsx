import { BatteryPanel } from "./BatteryPanel";
import { BottleneckPanel } from "./BottleneckPanel";
import { EventsPanel } from "./EventsPanel";
import { HardwarePanel } from "./HardwarePanel";
import { isLinux } from "../lib/platform";
import { MangoHudPanel } from "./MangoHudPanel";
import { RepairPanel } from "./RepairPanel";
import { ReportPanel } from "./ReportPanel";
import { useTranslation } from "react-i18next";
import { PageTitle } from "../components/ui/Page";

/** Ferramentas e diagnósticos. Cada seção é uma ferramenta explícita: nada roda sozinho. */
export function ToolsPage() {
  const { t } = useTranslation();
  return (
    <section className="flex flex-col gap-10">
      <PageTitle title={t("modules.tools.name")} lead={t("tools.intro")} />
      <BottleneckPanel />
      <HardwarePanel />
      <BatteryPanel />
      {isLinux() && <MangoHudPanel />}
      <EventsPanel />
      {!isLinux() && <RepairPanel />}
      <ReportPanel />
    </section>
  );
}

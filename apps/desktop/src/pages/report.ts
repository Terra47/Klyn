import type { BatteryDto, DiskHealthDto, EventGroupDto, HardwareDto } from "../bindings";

export type ReportData = {
  hardware: HardwareDto | null;
  disks: DiskHealthDto[] | null;
  battery: BatteryDto | null | undefined;
  events: EventGroupDto[] | null;
};

type T = (key: string, opts?: Record<string, unknown>) => string;

const dash = (v: string | number | null | undefined) =>
  v === null || v === undefined || v === "" ? "—" : String(v);

/**
 * Monta o relatório em Markdown. Inclui só o que as telas já mostram (equipamento, discos,
 * bateria, eventos). Nunca inclui nome do usuário, nome do computador, caminhos ou números de série.
 */
export function buildReport(data: ReportData, t: T, now: Date): string {
  const out: string[] = [];
  out.push(`# ${t("report.heading")}`, "", `${t("report.generated")}: ${now.toISOString()}`, "");
  const hw = data.hardware;
  if (hw) {
    out.push(`## ${t("hardware.title")}`, "");
    out.push(`- ${t("hardware.os")}: ${dash(hw.osCaption)} ${dash(hw.osVersion)}`);
    out.push(`- ${t("hardware.board")}: ${dash(hw.boardManufacturer)} ${dash(hw.boardProduct)}`);
    out.push(`- ${t("hardware.bios")}: ${dash(hw.biosVersion)}`);
    for (const c of hw.cpus) {
      out.push(
        `- ${t("hardware.cpu")}: ${c.name} (${dash(c.physicalCores)}/${dash(c.logicalProcessors)})`,
      );
    }
    for (const g of hw.gpus) out.push(`- GPU: ${g.name} ${dash(g.driverVersion)}`);
    out.push("");
  }
  if (data.disks) {
    out.push(`## ${t("diskHealth.title")}`, "");
    for (const d of data.disks) {
      out.push(
        `- ${d.name}: ${t(`diskHealth.state.${d.health}`, { defaultValue: d.health })}, ` +
          `${t("diskHealth.wear")}: ${dash(d.wearPercent)}, ${t("diskHealth.temperature")}: ${dash(d.temperatureC)}`,
      );
    }
    out.push("");
  }
  if (data.battery !== undefined) {
    out.push(`## ${t("battery.title")}`, "");
    if (data.battery === null) out.push(`- ${t("battery.none")}`);
    else {
      out.push(
        `- ${t("battery.charge")}: ${dash(data.battery.chargePercent)}`,
        `- ${t("battery.wear")}: ${dash(data.battery.wearPercent)}`,
        `- ${t("battery.cycles")}: ${dash(data.battery.cycleCount)}`,
      );
    }
    out.push("");
  }
  if (data.events) {
    out.push(`## ${t("events.title")}`, "");
    if (data.events.length === 0) out.push(`- ${t("events.none")}`);
    for (const e of data.events) {
      out.push(`- ${e.provider} #${e.eventId} (${e.log}): ${e.count}x, ${e.lastTime}`);
    }
    out.push("");
  }
  out.push(`_${t("report.privacy")}_`, "");
  return out.join("\n");
}

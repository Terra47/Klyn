import { memorySpeed } from "../lib/memoryModules";
import type { BatteryDto, DiskHealthDto, EventGroupDto, HardwareDto } from "../bindings";

export type ReportData = {
  hardware: HardwareDto | null;
  disks: DiskHealthDto[] | null;
  battery: BatteryDto | null | undefined;
  events: EventGroupDto[] | null;
  /** Linhas do resumo do estado atual (ver `buildSummary`); omitido se não houver. */
  summary?: string[];
};

type T = (key: string, opts?: Record<string, unknown>) => string;

const dash = (v: string | number | null | undefined) =>
  v === null || v === undefined || v === "" ? "—" : String(v);

const unit = (v: number | null | undefined, u: string) =>
  v === null || v === undefined ? "—" : `${v}${u}`;

/**
 * Monta o relatório em Markdown. Inclui só o que as telas já mostram (equipamento, discos,
 * bateria, eventos). Nunca inclui nome do usuário, nome do computador, caminhos ou números de série.
 */
export function buildReport(data: ReportData, t: T, now: Date, locale?: string): string {
  const out: string[] = [];
  out.push(
    `# ${t("report.heading")}`,
    "",
    `${t("report.generated")}: ${now.toLocaleString(locale)} (${now.toISOString()})`,
    "",
  );
  if (data.summary && data.summary.length > 0) {
    out.push(`## ${t("report.summaryTitle")}`, "", ...data.summary, "");
  }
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
    if (hw.memoryModules.length > 0) {
      const total = hw.memoryModules.reduce((n, m) => n + (m.capacityBytes ?? 0), 0);
      out.push(
        `- ${t("hardware.memory")}: ${
          hw.memorySlots == null
            ? t("hardware.slotsUnknown", { count: hw.memoryModules.length })
            : t("hardware.slots", { used: hw.memoryModules.length, total: hw.memorySlots })
        } · ${(total / 1024 ** 3).toFixed(1)} GiB`,
      );
      hw.memoryModules.forEach((m, i) => {
        out.push(
          `  - ${m.locator ?? t("hardware.module", { n: i + 1 })}: ` +
            [
              `${((m.capacityBytes ?? 0) / 1024 ** 3).toFixed(1)} GiB`,
              memorySpeed(m, t),
              m.manufacturer,
            ]
              .filter(Boolean)
              .join(" · "),
        );
      });
    }
    out.push("");
  }
  if (data.disks) {
    out.push(`## ${t("diskHealth.title")}`, "");
    for (const d of data.disks) {
      out.push(
        `- ${d.name}: ${t(`diskHealth.state.${d.health}`, { defaultValue: d.health })}, ` +
          `${t("diskHealth.wear")}: ${unit(d.wearPercent, "%")}, ${t("diskHealth.temperature")}: ${unit(d.temperatureC, " °C")}`,
      );
    }
    out.push("");
  }
  if (data.battery !== undefined) {
    out.push(`## ${t("battery.title")}`, "");
    if (data.battery === null) out.push(`- ${t("battery.none")}`);
    else {
      out.push(
        `- ${t("battery.charge")}: ${unit(data.battery.chargePercent, "%")}`,
        `- ${t("battery.wear")}: ${unit(data.battery.wearPercent, "%")}`,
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

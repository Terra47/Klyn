import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type HardwareDto as Hardware } from "../bindings";
import { formatBytes, formatNumber } from "../format";
import { memoryBelowRated, memorySpeed } from "../lib/memoryModules";

function Row({ label, value }: { label: string; value: string | null | undefined }) {
  return (
    <div className="flex justify-between gap-4 py-1 text-sm">
      <dt className="text-muted">{label}</dt>
      <dd className="selectable break-all text-right">
        {value && value.trim() !== "" ? value : "-"}
      </dd>
    </div>
  );
}

/** Descrição do equipamento como o Windows informa (WMI). Só leitura. */
export function HardwarePanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [hw, setHw] = useState<Hardware | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    void commands.getHardware().then((r) => {
      if (!alive) return;
      if (r.status === "ok") setHw(r.data);
      else setError(r.error);
    });
    return () => {
      alive = false;
    };
  }, []);

  const ghz = (mhz: number | null | undefined) =>
    mhz == null ? null : `${formatNumber(mhz / 1000, locale)} GHz`;

  return (
    <section aria-labelledby="hardware" className="border-t border-border pt-6">
      <h2 id="hardware" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("hardware.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("hardware.intro")}</p>
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {t("hardware.error", { reason: error })}
        </p>
      )}
      {hw === null ? (
        <p className="mt-3 text-sm text-muted">{error ? "" : t("hardware.loading")}</p>
      ) : (
        <div className="mt-3 grid gap-6 md:grid-cols-2">
          <div>
            <h3 className="text-sm font-medium">{t("hardware.system")}</h3>
            <dl className="mt-1">
              <Row label={t("hardware.os")} value={hw.osCaption} />
              <Row label={t("hardware.osVersion")} value={hw.osVersion} />
              <Row label={t("hardware.boardMaker")} value={hw.boardManufacturer} />
              <Row label={t("hardware.board")} value={hw.boardProduct} />
              <Row label={t("hardware.bios")} value={hw.biosVersion} />
            </dl>
          </div>
          <div>
            <h3 className="text-sm font-medium">{t("hardware.cpu")}</h3>
            {hw.cpus.length === 0 && <p className="text-sm text-muted">-</p>}
            {hw.cpus.map((c, i) => (
              <dl key={`${c.name}-${i}`} className="mt-1">
                <Row label={t("hardware.name")} value={c.name} />
                <Row
                  label={t("hardware.cores")}
                  value={
                    c.physicalCores == null && c.logicalProcessors == null
                      ? null
                      : t("hardware.coresValue", {
                          physical: c.physicalCores ?? "?",
                          logical: c.logicalProcessors ?? "?",
                        })
                  }
                />
                <Row label={t("hardware.clock")} value={ghz(c.maxClockMhz)} />
              </dl>
            ))}
          </div>
          <div>
            <h3 className="text-sm font-medium">{t("hardware.gpu")}</h3>
            {hw.gpus.length === 0 && <p className="text-sm text-muted">-</p>}
            {hw.gpus.map((g, i) => (
              <dl key={`${g.name}-${i}`} className="mt-1">
                <Row label={t("hardware.name")} value={g.name} />
                <Row label={t("hardware.driver")} value={g.driverVersion} />
              </dl>
            ))}
          </div>
          <div>
            <h3 className="text-sm font-medium">{t("hardware.memory")}</h3>
            {hw.memoryModules.length === 0 && <p className="text-sm text-muted">-</p>}
            {hw.memoryModules.length > 0 && (
              <p className="mt-1 text-xs text-muted">
                {hw.memorySlots == null
                  ? t("hardware.slotsUnknown", { count: hw.memoryModules.length })
                  : t("hardware.slots", {
                      used: hw.memoryModules.length,
                      total: hw.memorySlots,
                    })}
                {" · "}
                {formatBytes(
                  hw.memoryModules.reduce((n, m) => n + (m.capacityBytes ?? 0), 0),
                  locale,
                )}
              </p>
            )}
            {hw.memoryModules.map((m, i) => (
              <dl key={i} className="mt-1">
                <Row
                  label={m.locator ?? t("hardware.module", { n: i + 1 })}
                  value={[
                    formatBytes(m.capacityBytes ?? 0, locale),
                    memorySpeed(m, t),
                    m.manufacturer,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                />
              </dl>
            ))}
            {hw.memoryModules.some((m) => memoryBelowRated(m)) && (
              <p className="mt-2 text-xs text-muted">{t("hardware.xmpHint")}</p>
            )}
          </div>
          <div className="md:col-span-2">
            <h3 className="text-sm font-medium">{t("hardware.disks")}</h3>
            {hw.disks.length === 0 && <p className="text-sm text-muted">-</p>}
            {hw.disks.map((d, i) => (
              <dl key={`${d.model}-${i}`} className="mt-1">
                <Row
                  label={d.model}
                  value={[
                    d.sizeBytes == null ? null : formatBytes(d.sizeBytes, locale),
                    d.mediaType,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                />
              </dl>
            ))}
          </div>
        </div>
      )}
      <p className="mt-4 text-xs text-muted">{t("hardware.note")}</p>
    </section>
  );
}

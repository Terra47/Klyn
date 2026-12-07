import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type DiskGrowthDto, type VolumeDto_Serialize as Volume } from "../bindings";
import { formatBytes, formatNumber } from "../format";
import { formatDate } from "./FileHitList";

/** Como o uso de cada disco evoluiu e, se a tendência for clara, quando ele enche. */
export function DiskGrowthPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [rows, setRows] = useState<{ v: Volume; g: DiskGrowthDto }[] | null>(null);

  useEffect(() => {
    let alive = true;
    void (async () => {
      const vols = await commands.listVolumes();
      if (vols.status !== "ok") return;
      const out: { v: Volume; g: DiskGrowthDto }[] = [];
      for (const v of vols.data) {
        const g = await commands.diskGrowth(v.mount);
        if (g.status === "ok") out.push({ v, g: g.data });
      }
      if (alive) setRows(out);
    })();
    return () => {
      alive = false;
    };
  }, []);

  return (
    <section aria-labelledby="crescimento" className="border-t border-border pt-6">
      <h2 id="crescimento" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("growth.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("growth.intro")}</p>
      {rows === null ? (
        <p className="mt-3 text-sm text-muted">{t("cpu.waiting")}</p>
      ) : (
        <ul className="mt-3 flex flex-col gap-4">
          {rows.map(({ v, g }) => {
            const first = g.points[0];
            const last = g.points[g.points.length - 1];
            return (
              <li key={v.mount}>
                <p className="text-sm font-medium">{v.mount}</p>
                {first && last && g.points.length > 1 ? (
                  <p className="text-sm text-muted">
                    {t("growth.change", {
                      from: formatBytes(first.usedBytes ?? 0, locale),
                      to: formatBytes(last.usedBytes ?? 0, locale),
                      since: formatDate(first.atMs, locale),
                    })}
                  </p>
                ) : (
                  <p className="text-sm text-muted">{t("growth.few")}</p>
                )}
                {g.bytesPerDay != null && (
                  <p className="text-sm">
                    {g.bytesPerDay > 0
                      ? t("growth.rate", { size: formatBytes(g.bytesPerDay, locale) })
                      : t("growth.flat")}
                    {g.daysUntilFull != null &&
                      ` ${t("growth.full", { days: formatNumber(Math.round(g.daysUntilFull), locale) })}`}
                  </p>
                )}
                {g.bytesPerDay == null && g.points.length > 1 && (
                  <p className="text-xs text-muted">{t("growth.needMore")}</p>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}

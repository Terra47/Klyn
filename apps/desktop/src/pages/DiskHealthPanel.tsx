import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type DiskHealthDto as Disk } from "../bindings";
import { Button } from "../components/ui/Button";
import { Collapse } from "../components/ui/Collapse";
import { formatBytes, formatNumber } from "../format";

function Metric({ label, value }: { label: string; value: string | null }) {
  return (
    <div className="min-w-[8rem]">
      <dt className="text-xs text-muted">{label}</dt>
      <dd className="mt-0.5 text-sm tabular-nums">{value ?? "-"}</dd>
    </div>
  );
}

const KNOWN_ATTRS = new Set([
  1, 3, 4, 5, 7, 9, 10, 12, 177, 179, 181, 182, 187, 188, 190, 191, 192, 193, 194, 196, 197, 198,
  199, 200, 231, 233, 241, 242,
]);

function SmartTable({ disk, locale }: { disk: Disk; locale: string }) {
  const { t } = useTranslation();
  return (
    <div className="overflow-x-auto">
      <table className="w-full text-left text-xs tabular-nums">
        <thead className="text-muted">
          <tr>
            <th className="py-1 pr-3 font-normal">ID</th>
            <th className="py-1 pr-3 font-normal">{t("diskHealth.smart.attr")}</th>
            <th className="py-1 pr-3 text-right font-normal">{t("diskHealth.smart.current")}</th>
            <th className="py-1 pr-3 text-right font-normal">{t("diskHealth.smart.worst")}</th>
            <th className="py-1 pr-3 text-right font-normal">{t("diskHealth.smart.threshold")}</th>
            <th className="py-1 text-right font-normal">{t("diskHealth.smart.raw")}</th>
          </tr>
        </thead>
        <tbody>
          {disk.smart.map((a) => (
            <tr key={a.id} className="border-t border-border">
              <td className="py-1 pr-3">{a.id}</td>
              <td className="py-1 pr-3">
                {KNOWN_ATTRS.has(a.id)
                  ? t(`diskHealth.smart.names.a${a.id}`)
                  : t("diskHealth.smart.unknown")}
                {a.failing && (
                  <span className="ml-2 font-medium">{t("diskHealth.smart.failing")}</span>
                )}
              </td>
              <td className="py-1 pr-3 text-right">{a.current}</td>
              <td className="py-1 pr-3 text-right">{a.worst}</td>
              <td className="py-1 pr-3 text-right">{a.threshold === 0 ? "-" : a.threshold}</td>
              <td className="py-1 text-right">
                {a.raw == null ? "-" : formatNumber(a.raw, locale)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function DiskCard({ d, locale }: { d: Disk; locale: string }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const num = (v: number | null | undefined, suffix = "") =>
    v == null ? null : `${formatNumber(v, locale)}${suffix}`;
  const verdict = ["good", "caution", "bad"].includes(d.verdict) ? d.verdict : "unknown";
  const solid = verdict === "bad";
  return (
    <li className="border-t border-border pt-5 first:border-t-0 first:pt-0">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <span className="text-sm font-medium">{d.name}</span>
          <span className="ml-3 text-xs text-muted">
            {[d.mediaType, d.busType, d.sizeBytes == null ? null : formatBytes(d.sizeBytes, locale)]
              .filter(Boolean)
              .join(" · ")}
          </span>
        </div>
        <span
          className={`rounded border px-2 py-0.5 text-xs font-medium ${
            solid ? "border-text bg-text text-bg" : "border-border"
          }`}
        >
          {t(`diskHealth.verdict.${verdict}`)}
        </span>
      </div>
      <p className="mt-2 text-sm">{t(`diskHealth.verdictText.${verdict}`)}</p>
      {d.reasons.length > 0 && (
        <ul className="mt-2 list-disc pl-5 text-sm">
          {d.reasons.map((r) => (
            <li key={r}>{t(`diskHealth.reason.${r}`, { defaultValue: r })}</li>
          ))}
        </ul>
      )}
      <dl className="mt-4 flex flex-wrap gap-x-8 gap-y-3">
        <Metric label={t("diskHealth.temperature")} value={num(d.temperatureC, " °C")} />
        <Metric label={t("diskHealth.hours")} value={num(d.powerOnHours, " h")} />
        <Metric label={t("diskHealth.wear")} value={num(d.wearPercent, "%")} />
        <Metric label={t("diskHealth.reallocated")} value={num(d.reallocatedSectors)} />
        <Metric label={t("diskHealth.pending")} value={num(d.pendingSectors)} />
        <Metric label={t("diskHealth.uncorrectable")} value={num(d.uncorrectableSectors)} />
        <Metric label={t("diskHealth.readErrors")} value={num(d.readErrors)} />
        <Metric label={t("diskHealth.writeErrors")} value={num(d.writeErrors)} />
      </dl>
      {d.smart.length > 0 ? (
        <div className="mt-4">
          <button
            type="button"
            className="text-xs text-muted underline underline-offset-4 hover:text-text"
            aria-expanded={open}
            onClick={() => setOpen((v) => !v)}
          >
            {open
              ? t("diskHealth.smart.hide")
              : t("diskHealth.smart.show", { count: d.smart.length })}
          </button>
          <Collapse open={open}>
            <div className="pt-3">
              <SmartTable disk={d} locale={locale} />
            </div>
          </Collapse>
        </div>
      ) : (
        d.smartNote && (
          <p className="mt-4 text-xs text-muted">{t(`diskHealth.smartNote.${d.smartNote}`)}</p>
        )
      )}
    </li>
  );
}

/** Saúde dos discos: veredito em linguagem simples e, para quem quiser, a tabela SMART crua. */
export function DiskHealthPanel() {
  const { t, i18n } = useTranslation();
  const [disks, setDisks] = useState<Disk[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [reading, setReading] = useState(false);
  const canReadSmart =
    disks?.some((d) => d.device != null && d.smartNote === "needsAdmin") ?? false;

  const readSmart = async () => {
    setReading(true);
    setError(null);
    const r = await commands.getDiskHealthPrivileged();
    setReading(false);
    if (r.status === "ok") setDisks(r.data);
    else setError(t("diskHealth.readSmartError", { reason: r.error }));
  };

  const check = async () => {
    setBusy(true);
    setError(null);
    const r = await commands.getDiskHealth();
    setBusy(false);
    if (r.status === "ok") setDisks(r.data);
    else setError(t("diskHealth.error", { reason: r.error }));
  };

  return (
    <section aria-labelledby="discos" className="border-t border-border pt-6">
      <h2 id="discos" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("diskHealth.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("diskHealth.intro")}</p>
      <Button className="mt-3" variant="secondary" disabled={busy} onClick={() => void check()}>
        {busy ? t("diskHealth.checking") : disks ? t("diskHealth.recheck") : t("diskHealth.check")}
      </Button>
      {canReadSmart && (
        <div className="mt-3">
          <Button variant="secondary" disabled={reading} onClick={() => void readSmart()}>
            {reading ? t("diskHealth.readingSmart") : t("diskHealth.readSmart")}
          </Button>
          <p className="mt-2 text-xs text-muted">{t("diskHealth.readSmartHint")}</p>
        </div>
      )}
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {error}
        </p>
      )}
      {disks !== null && disks.length === 0 && (
        <p className="mt-3 text-sm text-muted">{t("diskHealth.none")}</p>
      )}
      {disks !== null && disks.length > 0 && (
        <div className="mt-5" role="status">
          <h3 className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("diskHealth.summaryTitle")}
          </h3>
          <ul className="mt-2 flex flex-col gap-1 text-sm">
            {disks.map((d, i) => {
              const state = ["Healthy", "Warning", "Unhealthy"].includes(d.health)
                ? d.health
                : "Unknown";
              const none = t("diskHealth.notProvided");
              return (
                <li key={`${d.name}-${i}`}>
                  <span className="font-medium">{d.name}</span>
                  {" · "}
                  {t("diskHealth.summaryState", { state: t(`diskHealth.state.${state}`) })}
                  {" · "}
                  {t("diskHealth.wear")}:{" "}
                  {d.wearPercent == null ? none : `${formatNumber(d.wearPercent, i18n.language)}%`}
                  {" · "}
                  {t("diskHealth.temperature")}:{" "}
                  {d.temperatureC == null
                    ? none
                    : `${formatNumber(d.temperatureC, i18n.language)} °C`}
                </li>
              );
            })}
          </ul>
        </div>
      )}
      {disks !== null && disks.length > 0 && (
        <ul className="mt-5 flex flex-col gap-5">
          {disks.map((d, i) => (
            <DiskCard key={`${d.name}-${i}`} d={d} locale={i18n.language} />
          ))}
        </ul>
      )}
      <p className="mt-5 text-xs text-muted">{t("diskHealth.footnote")}</p>
    </section>
  );
}

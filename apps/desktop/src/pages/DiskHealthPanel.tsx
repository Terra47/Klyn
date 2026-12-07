import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type DiskHealthDto as Disk } from "../bindings";
import { Button } from "../components/ui/Button";
import { formatBytes, formatNumber } from "../format";

function Row({ label, value }: { label: string; value: string | null | undefined }) {
  return (
    <div className="flex justify-between gap-4 py-0.5 text-sm">
      <dt className="text-muted">{label}</dt>
      <dd className="text-right">{value && value !== "" ? value : "—"}</dd>
    </div>
  );
}

/** Saúde dos discos como o Windows informa. Só roda quando a pessoa pede. */
export function DiskHealthPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [disks, setDisks] = useState<Disk[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const check = async () => {
    setBusy(true);
    setError(null);
    const r = await commands.getDiskHealth();
    setBusy(false);
    if (r.status === "ok") setDisks(r.data);
    else setError(r.error);
  };

  const num = (v: number | null | undefined, suffix = "") =>
    v == null ? null : `${formatNumber(v, locale)}${suffix}`;

  return (
    <section aria-labelledby="discos" className="rounded-lg border border-border bg-surface p-5">
      <h2 id="discos" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("diskHealth.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("diskHealth.intro")}</p>
      <Button className="mt-3" variant="secondary" disabled={busy} onClick={() => void check()}>
        {busy ? t("diskHealth.checking") : t("diskHealth.check")}
      </Button>
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {t("diskHealth.error", { reason: error })}
        </p>
      )}
      {disks !== null && disks.length === 0 && (
        <p className="mt-3 text-sm text-muted">{t("diskHealth.none")}</p>
      )}
      {disks !== null && disks.length > 0 && (
        <ul className="mt-4 flex flex-col gap-5">
          {disks.map((d, i) => (
            <li key={`${d.name}-${i}`}>
              <div className="flex flex-wrap items-baseline justify-between gap-2">
                <span className="text-sm font-medium">{d.name}</span>
                <span className="rounded border border-border px-1.5 py-0.5 text-xs">
                  {t(`diskHealth.state.${d.health}`, { defaultValue: d.health })}
                </span>
              </div>
              <dl className="mt-1">
                <Row
                  label={t("diskHealth.kind")}
                  value={[d.mediaType, d.busType].filter(Boolean).join(" · ")}
                />
                <Row
                  label={t("diskHealth.size")}
                  value={d.sizeBytes == null ? null : formatBytes(d.sizeBytes, locale)}
                />
                <Row label={t("diskHealth.temperature")} value={num(d.temperatureC, " °C")} />
                <Row label={t("diskHealth.wear")} value={num(d.wearPercent, "%")} />
                <Row label={t("diskHealth.hours")} value={num(d.powerOnHours, " h")} />
                <Row label={t("diskHealth.readErrors")} value={num(d.readErrors)} />
                <Row label={t("diskHealth.writeErrors")} value={num(d.writeErrors)} />
              </dl>
              {d.notes.length > 0 && (
                <ul className="mt-2 list-disc pl-5 text-sm">
                  {d.notes.map((n) => (
                    <li key={n}>{t(`diskHealth.note.${n}`, { defaultValue: n })}</li>
                  ))}
                </ul>
              )}
            </li>
          ))}
        </ul>
      )}
      <p className="mt-4 text-xs text-muted">{t("diskHealth.footnote")}</p>
    </section>
  );
}

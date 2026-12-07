import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type BatteryDto } from "../bindings";
import { Button } from "../components/ui/Button";
import { formatNumber } from "../format";

function Row({ label, value }: { label: string; value: string | null | undefined }) {
  return (
    <div className="flex justify-between gap-4 py-0.5 text-sm">
      <dt className="text-muted">{label}</dt>
      <dd className="text-right">{value && value !== "" ? value : "—"}</dd>
    </div>
  );
}

/** Bateria como o Windows informa. Só roda quando a pessoa pede. */
export function BatteryPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [done, setDone] = useState(false);
  const [battery, setBattery] = useState<BatteryDto | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const check = async () => {
    setBusy(true);
    setError(null);
    const r = await commands.getBattery();
    setBusy(false);
    if (r.status === "ok") {
      setBattery(r.data);
      setDone(true);
    } else setError(r.error);
  };

  const num = (v: number | null | undefined, suffix = "") =>
    v == null ? null : `${formatNumber(v, locale)}${suffix}`;

  return (
    <section aria-labelledby="bateria" className="rounded-lg border border-border bg-surface p-5">
      <h2 id="bateria" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("battery.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("battery.intro")}</p>
      <Button className="mt-3" variant="secondary" disabled={busy} onClick={() => void check()}>
        {busy ? t("battery.checking") : t("battery.check")}
      </Button>
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {t("battery.error", { reason: error })}
        </p>
      )}
      {done && battery === null && <p className="mt-3 text-sm text-muted">{t("battery.none")}</p>}
      {battery && (
        <>
          <dl className="mt-4">
            <Row label={t("battery.charge")} value={num(battery.chargePercent, "%")} />
            <Row
              label={t("battery.status")}
              value={
                battery.charging == null
                  ? null
                  : battery.charging
                    ? t("battery.charging")
                    : t("battery.notCharging")
              }
            />
            <Row label={t("battery.design")} value={num(battery.designMwh, " mWh")} />
            <Row label={t("battery.full")} value={num(battery.fullChargeMwh, " mWh")} />
            <Row label={t("battery.wear")} value={num(battery.wearPercent, "%")} />
            <Row label={t("battery.cycles")} value={num(battery.cycleCount)} />
          </dl>
          {battery.notes.length > 0 && (
            <ul className="mt-2 list-disc pl-5 text-sm">
              {battery.notes.map((n) => (
                <li key={n}>{t(`battery.note.${n}`, { defaultValue: n })}</li>
              ))}
            </ul>
          )}
        </>
      )}
      <p className="mt-4 text-xs text-muted">{t("battery.footnote")}</p>
    </section>
  );
}

import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type EventGroupDto as Group } from "../bindings";
import { Button } from "../components/ui/Button";

/** Eventos críticos e erros dos últimos 7 dias. Só roda quando a pessoa pede. */
export function EventsPanel() {
  const { t, i18n } = useTranslation();
  const [groups, setGroups] = useState<Group[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = async () => {
    setBusy(true);
    setError(null);
    const r = await commands.getCriticalEvents();
    setBusy(false);
    if (r.status === "ok") setGroups(r.data);
    else setError(r.error);
  };

  const when = (iso: string) => {
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? iso : d.toLocaleString(i18n.language);
  };

  return (
    <section aria-labelledby="eventos" className="rounded-lg border border-border bg-surface p-5">
      <h2 id="eventos" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("events.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("events.intro")}</p>
      <Button className="mt-3" variant="secondary" disabled={busy} onClick={() => void load()}>
        {busy ? t("events.loading") : t("events.load")}
      </Button>
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {t("events.error", { reason: error })}
        </p>
      )}
      {groups !== null && groups.length === 0 && (
        <p className="mt-3 text-sm text-muted">{t("events.none")}</p>
      )}
      {groups !== null && groups.length > 0 && (
        <ul className="mt-4 flex flex-col gap-4">
          {groups.map((g) => (
            <li key={`${g.log}-${g.provider}-${g.eventId}-${g.critical}`}>
              <div className="flex flex-wrap items-baseline justify-between gap-2">
                <span className="text-sm font-medium">
                  {g.provider} · {g.eventId}
                </span>
                <span className="rounded border border-border px-1.5 py-0.5 text-xs">
                  {g.critical ? t("events.critical") : t("events.errorLevel")}
                </span>
              </div>
              <p className="text-xs text-muted">
                {t("events.summary", { log: g.log, count: g.count, last: when(g.lastTime) })}
              </p>
              {g.hint && (
                <p className="mt-1 text-sm">{t(`events.hint.${g.hint}`, { defaultValue: "" })}</p>
              )}
            </li>
          ))}
        </ul>
      )}
      <p className="mt-4 text-xs text-muted">{t("events.footnote")}</p>
    </section>
  );
}

import { Fragment, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type EventGroupDto as Group } from "../bindings";
import { Button } from "../components/ui/Button";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { filterEvents, sortEvents, type EventFilter } from "../lib/events";

/** Eventos críticos e erros dos últimos 7 dias. Só roda quando a pessoa pede. */
export function EventsPanel() {
  const { t, i18n } = useTranslation();
  const [groups, setGroups] = useState<Group[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<EventFilter>("all");
  const [open, setOpen] = useState<Set<string>>(new Set());
  const shown = useMemo(() => filterEvents(sortEvents(groups ?? []), filter), [groups, filter]);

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
    <section aria-labelledby="eventos" className="border-t border-border pt-6">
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
        <>
          <div className="mt-4">
            <SegmentedControl
              label={t("events.filter")}
              options={(["all", "critical", "error"] as const).map((f) => ({
                value: f,
                label: t(`events.filters.${f}`),
              }))}
              value={filter}
              onValueChange={setFilter}
            />
          </div>
          {shown.length === 0 && <p className="mt-3 text-sm text-muted">{t("events.noMatch")}</p>}
          <ul className="mt-4 flex flex-col gap-4">
            {shown.map((g) => {
              const key = `${g.log}-${g.provider}-${g.eventId}-${g.critical}`;
              const hint = g.hint ? t(`events.hint.${g.hint}`, { defaultValue: "" }) : "";
              const tip = g.hint ? t(`events.tip.${g.hint}`, { defaultValue: "" }) : "";
              return (
                <Fragment key={key}>
                  <li>
                    <div className="flex flex-wrap items-baseline justify-between gap-2">
                      <span className="text-sm font-medium">
                        {g.eventId === 0 ? g.provider : `${g.provider} · ${g.eventId}`}
                      </span>
                      <span className="rounded border border-border px-1.5 py-0.5 text-xs">
                        {g.critical ? t("events.critical") : t("events.errorLevel")}
                      </span>
                    </div>
                    <p className="text-xs text-muted">
                      {t("events.summary", {
                        log: g.log,
                        count: g.count,
                        last: when(g.lastTime),
                      })}
                    </p>
                    {hint && <p className="mt-1 text-sm">{hint}</p>}
                    {tip && (
                      <>
                        <button
                          className="mt-1 text-xs text-muted underline hover:text-text"
                          aria-expanded={open.has(key)}
                          onClick={() =>
                            setOpen((prev) => {
                              const next = new Set(prev);
                              if (next.has(key)) next.delete(key);
                              else next.add(key);
                              return next;
                            })
                          }
                        >
                          {open.has(key) ? t("events.tipHide") : t("events.tipShow")}
                        </button>
                        {open.has(key) && <p className="mt-1 text-xs text-muted">{tip}</p>}
                      </>
                    )}
                  </li>
                </Fragment>
              );
            })}
          </ul>
        </>
      )}
      <p className="mt-4 text-xs text-muted">{t("events.footnote")}</p>
    </section>
  );
}

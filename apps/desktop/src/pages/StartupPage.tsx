import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes, formatCount } from "../format";
import { commands, type StartupItemDto as Item } from "../bindings";
import { Switch } from "../components/ui/Switch";
import { useToast } from "../components/ui/Toast";
import { ServicesPanel } from "./ServicesPanel";
import { PageTitle } from "../components/ui/Page";
import { SearchField } from "../components/ui/SearchField";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Select } from "../components/ui/Select";
import { isHeavy } from "../lib/startupHeavy";
import { CleanBootPanel } from "./CleanBootPanel";

export function StartupPage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [items, setItems] = useState<Item[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const toast = useToast();
  const [filter, setFilter] = useState<"all" | "running" | "on" | "off">("all");
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState("active");

  const load = async () => {
    const r = await commands.listStartupItems();
    if (r.status === "ok") {
      setItems(r.data);
      setError(null);
    } else {
      setError(r.error);
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = (items ?? []).filter(
      (i) =>
        (filter === "all" ||
          (filter === "running" ? !!i.impact : (filter === "on") === i.enabled)) &&
        (!q || `${i.name} ${i.publisher ?? ""} ${i.command}`.toLowerCase().includes(q)),
    );
    const mem = (i: Item) => i.impact?.workingSetBytes ?? -1;
    return list.sort((a, b) => {
      if (sort === "impact") return mem(b) - mem(a);
      if (sort === "active") {
        // Em execução primeiro (maior memória antes), depois os ativados, depois o resto.
        const rank = (i: Item) => (i.impact ? 2 : i.enabled ? 1 : 0);
        const d = rank(b) - rank(a);
        if (d !== 0) return d;
        if (rank(a) === 2) return mem(b) - mem(a);
      }
      return a.name.localeCompare(b.name, locale);
    });
  }, [items, filter, query, sort, locale]);
  const enabledCount = (items ?? []).filter((i) => i.enabled).length;
  const running = (items ?? []).filter((i) => i.impact);
  const heavyCount = (items ?? []).filter(isHeavy).length;
  const runningBytes = running.reduce((n, i) => n + (i.impact?.workingSetBytes ?? 0), 0);

  const toggle = async (item: Item, enabled: boolean) => {
    const r = await commands.setStartupItemEnabled(item.id, enabled);
    if (r.status === "error") {
      toast("failure", t("startup.changeFailed", { reason: r.error }));
    } else if (r.data.status === "done") {
      toast(
        "success",
        t(enabled ? "startup.nowEnabled" : "startup.nowDisabled", { name: item.name }),
      );
    } else {
      toast("failure", t("startup.changeFailed", { reason: r.data.detail ?? r.data.status }));
    }
    await load();
  };

  return (
    <section className="flex flex-col gap-10">
      <PageTitle title={t("modules.startup.name")} lead={t("startup.intro")} />

      {error && (
        <p role="alert" className="border-l-2 border-text pl-4 text-sm">
          {t("startup.error", { reason: error })}{" "}
          <button className="underline" onClick={() => void load()}>
            {t("quarantine.retry")}
          </button>
        </p>
      )}

      <section aria-labelledby="inicio" className="border-t border-border pt-6">
        <h2 id="inicio" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("startup.list")}
        </h2>
        {items === null ? (
          <p className="mt-3 text-sm text-muted">{error ? "" : t("cpu.waiting")}</p>
        ) : items.length === 0 ? (
          <p className="mt-3 text-sm text-muted">{t("startup.empty")}</p>
        ) : (
          <>
            <p className="mt-3 text-lg font-medium tabular-nums">
              {t("startup.summary", {
                count: formatCount(items.length, locale),
                on: formatCount(enabledCount, locale),
              })}
              <span className="ml-2 text-sm font-normal text-muted">
                {running.length > 0
                  ? t("startup.summaryRunning", {
                      count: running.length,
                      memory: formatBytes(runningBytes, locale),
                    })
                  : ""}
                {heavyCount > 0 ? ` · ${t("startup.summaryHeavy", { count: heavyCount })}` : ""}
              </span>
            </p>
            <CleanBootPanel items={items} reload={load} />
            <div className="mt-4 flex flex-wrap items-end gap-4">
              <SegmentedControl
                label={t("startup.filter")}
                options={(["all", "running", "on", "off"] as const).map((f) => ({
                  value: f,
                  label: t(`startup.filters.${f}`),
                }))}
                value={filter}
                onValueChange={setFilter}
              />
              <SearchField
                label={t("startup.search")}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                className="w-64"
              />
              <Select
                label={t("startup.sort")}
                hideLabel
                options={[
                  { value: "active", label: t("startup.sortActive") },
                  { value: "name", label: t("startup.sortName") },
                  { value: "impact", label: t("startup.sortImpact") },
                ]}
                value={sort}
                onValueChange={setSort}
              />
            </div>
            {shown.length === 0 ? (
              <p className="mt-6 text-sm text-muted">{t("startup.noMatch")}</p>
            ) : (
              <ul className="mt-4 divide-y divide-border border-y border-border">
                {shown.map((i) => (
                  <li
                    key={i.id}
                    className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-6 gap-y-1 py-4 min-[900px]:grid-cols-[minmax(0,1fr)_14rem_9rem]"
                  >
                    <div className="min-w-0">
                      <p className="truncate text-[0.95rem]" title={i.name}>
                        {i.name}
                      </p>
                      <p className="truncate text-xs text-muted" title={t("startup.signatureNote")}>
                        {[
                          i.publisher,
                          t(`startup.source.${i.source}`),
                          t(`startup.signature.${i.signature}`, { defaultValue: i.signature }),
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </p>
                      <p className="selectable truncate text-xs text-muted/70" title={i.command}>
                        {i.command}
                      </p>
                    </div>
                    <div
                      className="col-span-2 row-start-2 text-xs text-muted min-[900px]:col-span-1 min-[900px]:row-start-auto"
                      title={t("startup.impactNote")}
                    >
                      {i.impact
                        ? t("startup.impactValue", {
                            memory: formatBytes(i.impact.workingSetBytes ?? 0, locale),
                            cpu: ((i.impact.cpuTimeMs ?? 0) / 1000).toFixed(1),
                            count: i.impact.processes,
                          })
                        : t("startup.impactNone")}

                      {isHeavy(i) && (
                        <span
                          className="mt-1 inline-block rounded border border-text px-1.5 py-0.5 text-text"
                          title={t("startup.heavyNote")}
                        >
                          {t("startup.heavy")}
                        </span>
                      )}
                    </div>
                    <div className="flex flex-col items-end gap-1">
                      {i.canToggle ? (
                        <>
                          <Switch
                            hideLabel
                            label={`${i.name}: ${i.enabled ? t("startup.enabled") : t("startup.disabled")}`}
                            checked={i.enabled}
                            onCheckedChange={(v) => void toggle(i, v)}
                          />
                          {i.needsAdmin && (
                            <span
                              className="rounded border border-border px-1.5 py-0.5 text-xs text-muted"
                              title={t("startup.needsAdminNote")}
                            >
                              {t("startup.needsAdmin")}
                            </span>
                          )}
                        </>
                      ) : (
                        <span
                          className="rounded border border-border px-1.5 py-0.5 text-xs"
                          title={t("startup.cannotToggle")}
                        >
                          {i.enabled ? t("startup.enabled") : t("startup.disabled")}
                        </span>
                      )}
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
        <p className="mt-3 max-w-2xl text-xs text-muted">{t("startup.help")}</p>
      </section>

      <ServicesPanel />
    </section>
  );
}

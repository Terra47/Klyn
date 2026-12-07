import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { formatBytes } from "../format";
import { commands, type StartupItemDto as Item } from "../bindings";
import { Switch } from "../components/ui/Switch";
import { useToast } from "../components/ui/Toast";
import { ServicesPanel } from "./ServicesPanel";

export function StartupPage() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [items, setItems] = useState<Item[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const toast = useToast();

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
    <section className="flex flex-col gap-6">
      <header>
        <h1 className="text-2xl font-semibold tracking-tight">{t("modules.startup.name")}</h1>
        <p className="mt-1 text-muted">{t("startup.intro")}</p>
      </header>

      {error && (
        <p role="alert" className="rounded-lg border border-border bg-surface p-4 text-sm">
          {t("startup.error", { reason: error })}
        </p>
      )}

      <section aria-labelledby="inicio" className="rounded-lg border border-border bg-surface p-5">
        <h2 id="inicio" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("startup.list")}
        </h2>
        {items === null ? (
          <p className="mt-3 text-sm text-muted">{error ? "" : t("cpu.waiting")}</p>
        ) : items.length === 0 ? (
          <p className="mt-3 text-sm text-muted">{t("startup.empty")}</p>
        ) : (
          <div className="mt-3 overflow-x-auto">
            <table className="w-full text-left text-sm">
              <thead>
                <tr className="text-xs text-muted">
                  <th className="py-1 pr-3 font-medium">{t("startup.colName")}</th>
                  <th className="py-1 pr-3 font-medium">{t("startup.colSource")}</th>
                  <th className="py-1 pr-3 font-medium">{t("startup.colPublisher")}</th>
                  <th className="py-1 pr-3 font-medium">{t("startup.colState")}</th>
                  <th className="py-1 pr-3 font-medium" title={t("startup.impactNote")}>
                    {t("startup.colImpact")}
                  </th>
                  <th className="py-1 font-medium">{t("startup.colCommand")}</th>
                </tr>
              </thead>
              <tbody>
                {items.map((i) => (
                  <tr key={i.id} className="border-t border-border align-top">
                    <td className="py-1.5 pr-3">{i.name}</td>
                    <td className="py-1.5 pr-3 text-muted">{t(`startup.source.${i.source}`)}</td>
                    <td className="py-1.5 pr-3 text-muted" title={t("startup.publisherNote")}>
                      {i.publisher ?? "—"}
                      <span className="mt-0.5 block text-xs" title={t("startup.signatureNote")}>
                        {t(`startup.signature.${i.signature}`, { defaultValue: i.signature })}
                      </span>
                    </td>
                    <td className="py-1.5 pr-3">
                      {i.canToggle ? (
                        <>
                          <Switch
                            label={`${i.name}: ${i.enabled ? t("startup.enabled") : t("startup.disabled")}`}
                            checked={i.enabled}
                            onCheckedChange={(v) => void toggle(i, v)}
                          />
                          {i.needsAdmin && (
                            <span className="mt-1 block text-xs text-muted">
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
                    </td>
                    <td className="py-1.5 pr-3 text-xs text-muted" title={t("startup.impactNote")}>
                      {i.impact
                        ? t("startup.impactValue", {
                            memory: formatBytes(i.impact.workingSetBytes ?? 0, locale),
                            cpu: ((i.impact.cpuTimeMs ?? 0) / 1000).toFixed(1),
                            count: i.impact.processes,
                          })
                        : t("startup.impactNone")}
                    </td>
                    <td className="break-all py-1.5 text-xs text-muted">{i.command}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <p className="mt-3 text-xs text-muted">{t("startup.help")}</p>
      </section>

      <ServicesPanel />
    </section>
  );
}

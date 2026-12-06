import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type StartupItemDto as Item } from "../bindings";

export function StartupPage() {
  const { t } = useTranslation();
  const [items, setItems] = useState<Item[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    void commands.listStartupItems().then((r) => {
      if (!alive) return;
      if (r.status === "ok") {
        setItems(r.data);
        setError(null);
      } else {
        setError(r.error);
      }
    });
    return () => {
      alive = false;
    };
  }, []);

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
                  <th className="py-1 pr-3 font-medium">{t("startup.colState")}</th>
                  <th className="py-1 font-medium">{t("startup.colCommand")}</th>
                </tr>
              </thead>
              <tbody>
                {items.map((i) => (
                  <tr key={i.id} className="border-t border-border align-top">
                    <td className="py-1.5 pr-3">{i.name}</td>
                    <td className="py-1.5 pr-3 text-muted">{t(`startup.source.${i.source}`)}</td>
                    <td className="py-1.5 pr-3">
                      <span className="rounded border border-border px-1.5 py-0.5 text-xs">
                        {i.enabled ? t("startup.enabled") : t("startup.disabled")}
                      </span>
                    </td>
                    <td className="break-all py-1.5 text-xs text-muted">{i.command}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <p className="mt-3 text-xs text-muted">{t("startup.readOnly")}</p>
      </section>
    </section>
  );
}

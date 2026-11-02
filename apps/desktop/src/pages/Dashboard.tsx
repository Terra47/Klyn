import { Channel } from "@tauri-apps/api/core";
import { Link } from "@tanstack/react-router";
import { ArrowRight } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type CpuSample_Deserialize as CpuSample } from "../bindings";
import { MetricIndicator } from "../components/ui/MetricIndicator";
import { formatNumber, toCpuView } from "../format";
import { MODULES } from "../modules";

export function Dashboard() {
  const { t, i18n } = useTranslation();
  const [sample, setSample] = useState<CpuSample | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Transmissão de amostras de CPU vinda do núcleo Rust.
  useEffect(() => {
    const channel = new Channel<CpuSample>();
    channel.onmessage = setSample;
    void commands.streamCpu(channel).then((result) => {
      if (result.status === "error") setError(result.error);
    });
    // O canal é fechado pelo Rust quando a janela some; nada a cancelar aqui.
  }, []);

  // Reduz a amostragem quando a janela não está visível.
  useEffect(() => {
    const report = () => void commands.setWindowVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", report);
    return () => document.removeEventListener("visibilitychange", report);
  }, []);

  const view = sample ? toCpuView(sample, i18n.language) : null;
  const source = view?.source ?? "—";

  return (
    <div className="flex flex-col gap-8">
      <header>
        <h1 className="text-3xl font-semibold tracking-tight">{t("dashboard.welcome")}</h1>
        <p className="mt-1 text-muted">{t("dashboard.subtitle")}</p>
      </header>

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-3">
        {error ? (
          <MetricIndicator
            label={t("cpu.title")}
            value={null}
            unit=""
            window=""
            source={source}
            sourceLabel={t("cpu.source")}
            unavailableText={t("cpu.error")}
            unavailableReason={error}
            locale={i18n.language}
          />
        ) : view === null ? (
          <MetricIndicator
            label={t("cpu.title")}
            value={null}
            unit=""
            window=""
            source={source}
            sourceLabel={t("cpu.source")}
            unavailableText={t("cpu.waiting")}
            locale={i18n.language}
          />
        ) : view.kind === "value" ? (
          <MetricIndicator
            label={t("cpu.title")}
            value={Number(sample?.value)}
            unit={view.unit}
            window={t("cpu.window", { seconds: formatNumber(view.windowMs / 1000, i18n.language) })}
            source={view.source}
            sourceLabel={t("cpu.source")}
            unavailableText={t("cpu.unavailable")}
            locale={i18n.language}
          />
        ) : (
          <MetricIndicator
            label={t("cpu.title")}
            value={null}
            unit=""
            window=""
            source={view.source}
            sourceLabel={t("cpu.source")}
            unavailableText={t("cpu.unavailable")}
            unavailableReason={view.reason}
            locale={i18n.language}
          />
        )}
        {(["memory", "storage"] as const).map((id) => (
          <MetricIndicator
            key={id}
            label={t(`modules.${id}.name`)}
            value={null}
            unit=""
            window=""
            source="—"
            sourceLabel={t("cpu.source")}
            unavailableText={t("dashboard.notYet")}
            unavailableReason={t("modules.arrives", {
              phase: MODULES.find((m) => m.id === id)?.phase,
            })}
            locale={i18n.language}
          />
        ))}
      </div>

      <section aria-labelledby="atalhos" className="flex flex-col gap-3">
        <h2 id="atalhos" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("dashboard.shortcuts")}
        </h2>
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
          {MODULES.filter((m) => m.id !== "dashboard").map(({ id, path, icon: Icon }) => (
            <Link
              key={id}
              to={path}
              className="group flex items-center gap-4 rounded-lg border border-border bg-surface p-4 transition-colors hover:bg-surface-2"
            >
              <span className="flex h-11 w-11 shrink-0 items-center justify-center rounded-md bg-accent text-accent-fg">
                <Icon size={20} aria-hidden />
              </span>
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="font-medium">{t(`modules.${id}.name`)}</span>
                <span className="truncate text-sm text-muted">
                  {t(`modules.${id}.description`)}
                </span>
              </span>
              <ArrowRight
                aria-hidden
                size={16}
                className="text-muted transition-transform group-hover:translate-x-0.5"
              />
            </Link>
          ))}
        </div>
      </section>
    </div>
  );
}

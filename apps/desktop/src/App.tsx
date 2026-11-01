import { Channel } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { commands, type CpuSample_Deserialize as CpuSample } from "./bindings";
import { formatNumber, toCpuView } from "./format";
import { useTranslation } from "react-i18next";
import { Logo } from "./components/Logo";

export default function App() {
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

  return (
    <main className="mx-auto flex h-full max-w-3xl flex-col justify-center gap-6 px-8">
      <h1 className="text-sm">
        <Logo />
      </h1>
      <section aria-live="polite" className="rounded-lg border border-border bg-surface p-6">
        <h2 className="text-sm text-muted">{t("cpu.title")}</h2>
        {error ? (
          <p className="mt-3 text-text">
            {t("cpu.error")}: {error}
          </p>
        ) : view === null ? (
          <p className="mt-3 text-muted">{t("cpu.waiting")}</p>
        ) : view.kind === "value" ? (
          <>
            <p className="mt-3 text-5xl font-semibold tabular-nums">
              {view.text}
              <span className="ml-1 text-2xl text-muted">{view.unit}</span>
            </p>
            <p className="mt-3 text-xs text-muted">
              {t("cpu.window", { seconds: formatNumber(view.windowMs / 1000, i18n.language) })} ·{" "}
              {t("cpu.source")}: {view.source}
            </p>
          </>
        ) : (
          <>
            <p className="mt-3 text-text">{t("cpu.unavailable")}</p>
            <p className="mt-1 text-xs text-muted">
              {view.reason} · {t("cpu.source")}: {view.source}
            </p>
          </>
        )}
      </section>
    </main>
  );
}

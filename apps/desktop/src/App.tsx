import { Channel } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { commands, type CpuSample_Deserialize as CpuSample } from "./bindings";
import { toCpuView } from "./format";
import { t } from "./strings";

export default function App() {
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

  const view = sample ? toCpuView(sample) : null;

  return (
    <main className="mx-auto flex h-full max-w-3xl flex-col justify-center gap-6 px-8">
      <h1 className="text-sm font-medium tracking-wide text-neutral-400">{t.appName}</h1>
      <section aria-live="polite" className="rounded-xl border border-neutral-800 p-6">
        <h2 className="text-sm text-neutral-400">{t.cpuTitle}</h2>
        {error ? (
          <p className="mt-3 text-neutral-200">
            {t.errorTitle}: {error}
          </p>
        ) : view === null ? (
          <p className="mt-3 text-neutral-500">{t.waiting}</p>
        ) : view.kind === "value" ? (
          <>
            <p className="mt-3 text-5xl font-semibold tabular-nums">
              {view.text}
              <span className="ml-1 text-2xl text-neutral-400">{view.unit}</span>
            </p>
            <p className="mt-3 text-xs text-neutral-500">
              {t.windowLabel(view.windowMs)} · {t.sourceLabel}: {view.source}
            </p>
          </>
        ) : (
          <>
            <p className="mt-3 text-neutral-200">{t.unavailable}</p>
            <p className="mt-1 text-xs text-neutral-500">
              {view.reason} · {t.sourceLabel}: {view.source}
            </p>
          </>
        )}
      </section>
    </main>
  );
}

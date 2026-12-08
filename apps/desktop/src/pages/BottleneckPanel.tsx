import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { Button } from "../components/ui/Button";
import { formatBytes } from "../format";
import { attentionPoints, type Attention } from "../lib/bottleneck";
import { useSnapshot } from "../lib/snapshot";

/**
 * Resumo de gargalo: cruza o que o app já lê (memória, disco do sistema, processos, eventos
 * críticos) e diz em poucas frases onde está o principal ponto de atenção agora.
 */
export function BottleneckPanel() {
  const { t, i18n } = useTranslation();
  const { snapshot } = useSnapshot();
  const [busy, setBusy] = useState(false);
  const [points, setPoints] = useState<Attention[] | null>(null);

  const run = async () => {
    setBusy(true);
    const [procs, events] = await Promise.all([
      commands.listProcesses(),
      commands.getCriticalEvents(),
    ]);
    setPoints(
      attentionPoints(
        snapshot,
        procs.status === "ok" ? procs.data : null,
        events.status === "ok" ? events.data : null,
      ),
    );
    setBusy(false);
  };

  const sentence = (p: Attention) =>
    t(`bottleneck.${p.key}`, {
      ...p.params,
      topBytes: formatBytes(Number(p.params.topBytes ?? 0), i18n.language),
    });

  return (
    <section aria-labelledby="gargalo" className="border-t border-border pt-6">
      <h2 id="gargalo" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("bottleneck.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("bottleneck.intro")}</p>
      <Button className="mt-3" variant="secondary" disabled={busy} onClick={() => void run()}>
        {busy ? t("bottleneck.running") : t("bottleneck.run")}
      </Button>
      {points !== null && (
        <div className="mt-4 text-sm" aria-live="polite">
          {points.length === 0 ? (
            <p>{t("bottleneck.none")}</p>
          ) : (
            <>
              <p>
                <span className="text-muted">{t("bottleneck.main")}: </span>
                {sentence(points[0] as Attention)}
              </p>
              {points.length > 1 && (
                <p className="mt-2 text-muted">
                  {t("bottleneck.also")} {points.slice(1).map(sentence).join(" ")}
                </p>
              )}
            </>
          )}
          <p className="mt-2 text-xs text-muted">{t("bottleneck.note")}</p>
        </div>
      )}
    </section>
  );
}

import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ReliefCandidateDto, type ReliefResultDto_Serialize } from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { Collapse } from "../components/ui/Collapse";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { ErrorState, LoadingState } from "../components/ui/states";
import { formatBytes } from "../format";

type Phase =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "review"; items: ReliefCandidateDto[] }
  | { kind: "applying" }
  | { kind: "done"; result: ReliefResultDto_Serialize }
  | { kind: "error"; reason: string };

/**
 * "Liberar memória": revisão ANTES de qualquer mudança. Lista só programas em segundo plano, sem
 * janela aberta, de uma lista fechada do núcleo. Nada é marcado à força: o Edge começa desmarcado.
 * Depois de encerrar, mostra a memória realmente liberada (medida), sem número inventado.
 */
export function ReliefPanel({
  onDone,
  candidates,
}: {
  onDone: () => void;
  /** Leitura de agora dos candidatos (só para mostrar a contagem no botão); `null` se ainda não veio. */
  candidates?: readonly ReliefCandidateDto[] | null;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [confirm, setConfirm] = useState(false);

  async function look() {
    setPhase({ kind: "loading" });
    const r = await commands.memoryReliefCandidates();
    if (r.status === "error") {
      setPhase({ kind: "error", reason: r.error });
      return;
    }
    setPicked(new Set(r.data.filter((c) => c.reason !== "edge").map((c) => c.pid)));
    setPhase({ kind: "review", items: r.data });
  }

  async function apply() {
    const pids = [...picked];
    setPhase({ kind: "applying" });
    const r = await commands.memoryReliefApply(pids);
    if (r.status === "error") {
      setPhase({ kind: "error", reason: r.error });
      return;
    }
    setPhase({ kind: "done", result: r.data });
    onDone();
  }

  const items = phase.kind === "review" ? phase.items : [];
  const chosenBytes = items
    .filter((c) => picked.has(c.pid))
    .reduce((sum, c) => sum + (c.privateBytes ?? 0), 0);
  const hasEdge = items.some((c) => c.reason === "edge");

  return (
    <div className="flex flex-col gap-4">
      <p className="max-w-2xl text-sm text-muted">{t("relief.intro")}</p>

      {(phase.kind === "idle" || phase.kind === "done" || phase.kind === "error") && (
        <div>
          <Button variant="secondary" onClick={() => void look()}>
            {candidates == null
              ? t("relief.look")
              : candidates.length === 0
                ? t("relief.lookNone")
                : t("relief.lookPreview", {
                    count: candidates.length,
                    size: formatBytes(
                      candidates.reduce((sum, c) => sum + (c.privateBytes ?? 0), 0),
                      locale,
                    ),
                  })}
          </Button>
        </div>
      )}

      {phase.kind === "loading" && <LoadingState title={t("relief.loading")} />}
      {phase.kind === "applying" && <LoadingState title={t("relief.applying")} />}
      {phase.kind === "error" && <ErrorState title={t("relief.error", { reason: phase.reason })} />}

      <Collapse open={phase.kind === "review"}>
        {phase.kind === "review" && items.length === 0 ? (
          <p className="max-w-2xl border-l-2 border-text pl-4 text-sm">{t("relief.none")}</p>
        ) : (
          <div className="flex flex-col gap-3">
            <ul className="divide-y divide-border border-y border-border">
              {items.map((c) => (
                <li key={c.pid} className="flex items-start justify-between gap-4 py-3">
                  <div className="flex flex-col gap-1">
                    <Checkbox
                      label={`${c.name} (${c.pid})`}
                      checked={picked.has(c.pid)}
                      onCheckedChange={(on) => {
                        const next = new Set(picked);
                        if (on) next.add(c.pid);
                        else next.delete(c.pid);
                        setPicked(next);
                      }}
                    />
                    <span className="pl-8 text-xs text-muted">
                      {t(`relief.reasons.${c.reason}`)}
                      {c.reason === "edge" && ` ${t("relief.edgeWarning")}`}
                    </span>
                  </div>
                  <span className="whitespace-nowrap text-sm tabular-nums">
                    {c.privateBytes == null ? "—" : formatBytes(c.privateBytes, locale)}
                  </span>
                </li>
              ))}
            </ul>
            <p className="max-w-2xl text-xs text-muted">
              {t("relief.estimate", { size: formatBytes(chosenBytes, locale) })}
              {hasEdge && ` ${t("relief.edgeNote")}`}
            </p>
            <div className="flex gap-3">
              <Button
                variant="danger"
                disabled={picked.size === 0}
                onClick={() => setConfirm(true)}
              >
                {t("relief.end", { count: picked.size })}
              </Button>
              <Button variant="ghost" onClick={() => setPhase({ kind: "idle" })}>
                {t("relief.cancel")}
              </Button>
            </div>
          </div>
        )}
      </Collapse>

      {phase.kind === "done" && <ReliefResult result={phase.result} locale={locale} />}

      <ConfirmDialog
        open={confirm}
        onOpenChange={setConfirm}
        danger
        title={t("relief.confirmTitle", { count: picked.size })}
        description={t("relief.confirmBody")}
        confirmLabel={t("relief.confirmEnd")}
        cancelLabel={t("relief.cancel")}
        onConfirm={() => void apply()}
      />

      <p className="max-w-2xl text-xs text-muted">{t("relief.cacheNote")}</p>
    </div>
  );
}

function ReliefResult({ result, locale }: { result: ReliefResultDto_Serialize; locale: string }) {
  const { t } = useTranslation();
  const ended = result.items.filter((i) => i.status === "succeeded").length;
  const failed = result.items.length - ended;
  const freed = result.freedBytes;
  return (
    <div
      role="status"
      className="flex max-w-2xl flex-col gap-1 border-l-2 border-text pl-4 text-sm"
    >
      <p className="font-medium">{t("relief.resultEnded", { count: ended })}</p>
      {failed > 0 && <p className="text-muted">{t("relief.resultFailed", { count: failed })}</p>}
      <p>
        {freed == null
          ? t("relief.freedUnknown")
          : freed > 0
            ? t("relief.freed", { size: formatBytes(freed, locale) })
            : t("relief.freedNone")}
      </p>
      <ul className="mt-2 flex flex-col gap-1 text-xs">
        {result.items.map((i) => (
          <li key={i.pid}>
            <span className="font-medium">{i.name || `PID ${i.pid}`}</span>
            {" · "}
            {t(`relief.itemStatus.${i.status}`, { defaultValue: i.status })}
            {i.detail ? <span className="text-muted">{` · ${i.detail}`}</span> : null}
          </li>
        ))}
      </ul>
      <p className="text-xs text-muted">{t("relief.mayReopen")}</p>
    </div>
  );
}

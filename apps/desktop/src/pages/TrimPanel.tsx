import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type TrimCandidateDto, type TrimResultDto } from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { ErrorState, LoadingState } from "../components/ui/states";
import { formatBytes } from "../format";

type Phase =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "review"; items: TrimCandidateDto[] }
  | { kind: "applying" }
  | { kind: "done"; result: TrimResultDto }
  | { kind: "error"; reason: string };

/**
 * Reduz o conjunto de trabalho de apps da lista "secundários" do Modo Foco que você quer manter
 * abertos. Não encerra nada: o Windows move páginas ociosas para o cache e a paginação, e o app
 * pode demorar um instante a mais para responder quando você voltar a ele. É uma ação separada de
 * "Liberar memória" e só acontece quando você pede.
 */
export function TrimPanel({ onDone }: { onDone: () => void }) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });
  const [picked, setPicked] = useState<Set<number>>(new Set());

  async function look() {
    setPhase({ kind: "loading" });
    const r = await commands.trimReview();
    if (r.status === "error") {
      setPhase({ kind: "error", reason: r.error });
      return;
    }
    setPicked(new Set(r.data.map((c) => c.pid)));
    setPhase({ kind: "review", items: r.data });
  }

  async function apply() {
    setPhase({ kind: "applying" });
    const r = await commands.trimApply([...picked]);
    if (r.status === "error") {
      setPhase({ kind: "error", reason: r.error });
      return;
    }
    setPhase({ kind: "done", result: r.data });
    onDone();
  }

  const items = phase.kind === "review" ? phase.items : [];
  const bytes = (n: number | null | undefined) => (n == null ? "—" : formatBytes(n, locale));

  return (
    <div className="flex flex-col gap-4">
      <p className="max-w-2xl text-sm text-muted">{t("trim.intro")}</p>

      {(phase.kind === "idle" || phase.kind === "done" || phase.kind === "error") && (
        <div>
          <Button variant="secondary" onClick={() => void look()}>
            {t("trim.look")}
          </Button>
        </div>
      )}
      {phase.kind === "loading" && <LoadingState title={t("trim.loading")} />}
      {phase.kind === "applying" && <LoadingState title={t("trim.applying")} />}
      {phase.kind === "error" && <ErrorState title={t("trim.error", { reason: phase.reason })} />}

      {phase.kind === "review" &&
        (items.length === 0 ? (
          <p className="max-w-2xl border-l-2 border-text pl-4 text-sm">{t("trim.none")}</p>
        ) : (
          <div className="flex flex-col gap-3">
            <ul className="divide-y divide-border border-y border-border">
              {items.map((c) => (
                <li key={c.pid} className="flex items-center justify-between gap-4 py-3">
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
                  <span className="whitespace-nowrap text-sm tabular-nums">
                    {bytes(c.workingSetBytes)}
                  </span>
                </li>
              ))}
            </ul>
            <div className="flex gap-3">
              <Button disabled={picked.size === 0} onClick={() => void apply()}>
                {t("trim.apply", { count: picked.size })}
              </Button>
              <Button variant="ghost" onClick={() => setPhase({ kind: "idle" })}>
                {t("trim.cancel")}
              </Button>
            </div>
          </div>
        ))}

      {phase.kind === "done" && (
        <div
          role="status"
          className="flex max-w-2xl flex-col gap-1 border-l-2 border-text pl-4 text-sm"
        >
          <p className="font-medium">
            {t("trim.reduced", { size: bytes(phase.result.reducedBytes) })}
          </p>
          <ul className="mt-2 flex flex-col gap-1 text-xs">
            {phase.result.items.map((i) => (
              <li key={i.pid}>
                <span className="font-medium">{i.name || `PID ${i.pid}`}</span>
                {" · "}
                {i.status === "trimmed"
                  ? t("trim.itemDone", { before: bytes(i.beforeBytes), after: bytes(i.afterBytes) })
                  : t("trim.itemFailed", {
                      reason: t(`trim.errors.${i.detail}`, { defaultValue: i.detail ?? "" }),
                    })}
              </li>
            ))}
          </ul>
          <p className="text-xs text-muted">{t("trim.mayComeBack")}</p>
        </div>
      )}
    </div>
  );
}

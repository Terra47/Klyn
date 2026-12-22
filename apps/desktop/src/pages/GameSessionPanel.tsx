import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type GameSessionDto_Serialize as Session,
  type GameSessionsDto_Serialize as Sessions,
} from "../bindings";
import { Button } from "../components/ui/Button";
import { Switch } from "../components/ui/Switch";
import { useToast } from "../components/ui/Toast";
import { formatNumber } from "../format";

const num = (v: number | null, loc: string) => (v == null ? "-" : formatNumber(v, loc));

const EVENT = "klyn-game-session-changed";

type StatKey = "cpu" | "ram" | "gpu" | "cpuTemp" | "gpuTemp";
const ROWS: { key: StatKey; unit: string }[] = [
  { key: "cpu", unit: "%" },
  { key: "gpu", unit: "%" },
  { key: "ram", unit: "%" },
  { key: "cpuTemp", unit: "°C" },
  { key: "gpuTemp", unit: "°C" },
];

function SessionCard({ s, onDelete }: { s: Session; onDelete: () => void }) {
  const { t, i18n } = useTranslation();
  const loc = i18n.language;
  const start = new Date(s.startedMs ?? 0).toLocaleString(loc);
  const minutes = Math.max(1, Math.round((s.durationSeconds ?? 0) / 60));
  return (
    <li className="flex flex-col gap-3 rounded-lg border border-border p-4">
      <div className="flex items-baseline justify-between gap-4">
        <div>
          <p className="selectable font-medium">{s.name ?? t("gameReport.unnamed")}</p>
          <p className="text-xs text-muted">
            {start} · {t("gameReport.minutes", { count: minutes })}
          </p>
        </div>
        <Button variant="secondary" onClick={onDelete}>
          {t("gameReport.delete")}
        </Button>
      </div>
      <table className="w-full text-xs">
        <thead>
          <tr className="text-left text-muted">
            <th className="py-1 font-normal">{t("gameReport.metric")}</th>
            <th className="py-1 font-normal">{t("gameReport.avg")}</th>
            <th className="py-1 font-normal">{t("gameReport.p95")}</th>
            <th className="py-1 font-normal">{t("gameReport.max")}</th>
          </tr>
        </thead>
        <tbody>
          {ROWS.map(({ key, unit }) => {
            const v = s[key];
            return (
              <tr key={key} className="border-t border-border">
                <th className="py-1 text-left font-normal">{t(`gameReport.rows.${key}`)}</th>
                {v ? (
                  <>
                    <td>
                      {num(v.avg, loc)} {unit}
                    </td>
                    <td>
                      {num(v.p95, loc)} {unit}
                    </td>
                    <td>
                      {num(v.max, loc)} {unit}
                    </td>
                  </>
                ) : (
                  <td colSpan={3} className="text-muted">
                    {t("gameReport.unavailable")}
                  </td>
                )}
              </tr>
            );
          })}
          <tr className="border-t border-border">
            <th className="py-1 text-left font-normal">{t("gameReport.rows.fps")}</th>
            {s.fps ? (
              <>
                <td>{num(s.fps.avg, loc)}</td>
                <td>{num(s.fps.p95, loc)}</td>
                <td>{num(s.fps.max, loc)}</td>
              </>
            ) : (
              <td colSpan={3} className="text-muted">
                {t("gameReport.fpsUnavailable")}
              </td>
            )}
          </tr>
        </tbody>
      </table>
      <p className="text-xs">
        <span className="text-muted">{t("gameReport.likely")}: </span>
        {t(`gameReport.bottleneck.${s.bottleneck}`)}
      </p>
    </li>
  );
}

/** Relatório de sessão de jogo: só mede o sistema durante o jogo e mostra depois. */
export function GameSessionPanel() {
  const { t } = useTranslation();
  const toast = useToast();
  const [data, setData] = useState<Sessions | null>(null);

  const apply = useCallback(
    (r: { status: "ok"; data: Sessions } | { status: "error"; error: string }) => {
      if (r.status === "ok") setData(r.data);
      else toast("failure", r.error);
    },
    [toast],
  );

  const reload = useCallback(async () => {
    const r = await commands.gameSessionsGet();
    if (r.status === "ok") setData(r.data);
  }, []);

  useEffect(() => {
    void reload();
    let off: (() => void) | undefined;
    void listen(EVENT, () => void reload()).then((u) => {
      off = u;
    });
    return () => off?.();
  }, [reload]);

  if (!data || !data.supported) return null;
  return (
    <section className="flex max-w-2xl flex-col gap-4 text-sm">
      <h2 className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("gameReport.title")}
      </h2>
      <p className="text-xs text-muted">{t("gameReport.intro")}</p>
      <div>
        <Switch
          label={t("gameReport.enable")}
          checked={data.enabled}
          onCheckedChange={(v) => void commands.gameSessionsSetEnabled(v).then(apply)}
        />
        <p className="ml-8 mt-1 text-xs text-muted">{t("gameReport.enableHelp")}</p>
      </div>
      <p className="text-xs text-muted">
        {data.rtssDetected ? t("gameReport.rtssOn") : t("gameReport.rtssOff")}
      </p>
      {data.running && <p role="status">{t("gameReport.running")}</p>}
      {data.sessions.length === 0 ? (
        <p className="text-muted">{t("gameReport.empty")}</p>
      ) : (
        <>
          <ul className="flex flex-col gap-3">
            {data.sessions.map((s) => (
              <SessionCard
                key={s.id}
                s={s}
                onDelete={() => void commands.gameSessionDelete(s.id).then(apply)}
              />
            ))}
          </ul>
          <div>
            <Button
              variant="secondary"
              onClick={() => void commands.gameSessionsClear().then(apply)}
            >
              {t("gameReport.clear")}
            </Button>
          </div>
        </>
      )}
    </section>
  );
}

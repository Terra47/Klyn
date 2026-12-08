import { useTranslation } from "react-i18next";
import { formatBytes } from "../format";
import { useIoRates } from "../lib/useIoRates";

/** Disco e rede em MB/s, sob os gráficos. Sem leitura aparece o motivo, nunca um número inventado. */
export function IoIndicators() {
  const { t, i18n } = useTranslation();
  const { rates, error } = useIoRates();
  const locale = i18n.language;

  const value = (v: number | null | undefined, why: string) => {
    if (v != null) return `${formatBytes(v, locale)}/s`;
    if (error) return <span title={error}>{t("performance.io.unavailable")}</span>;
    if (!rates || rates.measuring) return t("performance.io.measuring");
    return <span title={why}>{t("performance.io.unavailable")}</span>;
  };
  const why = rates?.notes.join(" · ") ?? "";

  const rows: Array<[string, Array<[string, number | null | undefined]>]> = [
    [
      "disk",
      [
        ["read", rates?.diskReadBps],
        ["write", rates?.diskWriteBps],
      ],
    ],
    [
      "network",
      [
        ["down", rates?.netDownBps],
        ["up", rates?.netUpBps],
      ],
    ],
  ];

  return (
    <div className="grid gap-8 sm:grid-cols-2" aria-label={t("performance.io.title")}>
      {rows.map(([group, items]) => (
        <div key={group}>
          <h2 className="mb-2 text-xs font-medium uppercase tracking-widest text-muted">
            {t(`performance.io.${group}`)}
          </h2>
          <dl className="grid grid-cols-2 gap-4">
            {items.map(([key, v]) => (
              <div key={key}>
                <dt className="text-xs text-muted">{t(`performance.io.${key}`)}</dt>
                <dd className="text-xl font-semibold tabular-nums">{value(v, why)}</dd>
              </div>
            ))}
          </dl>
        </div>
      ))}
    </div>
  );
}

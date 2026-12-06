import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ResidueDto as Residue } from "../bindings";
import { Button } from "../components/ui/Button";
import { formatBytes, formatNumber } from "../format";

/** Pastas de dados que talvez sobraram de aplicativos desinstalados. Só mostra: é uma suposição. */
export function ResiduesPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [rows, setRows] = useState<Residue[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const search = async () => {
    setBusy(true);
    setError(null);
    const r = await commands.residueCandidates();
    setBusy(false);
    if (r.status === "ok") setRows(r.data);
    else setError(r.error);
  };

  return (
    <section aria-labelledby="residuos" className="rounded-lg border border-border bg-surface p-5">
      <h2 id="residuos" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("residues.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("residues.intro")}</p>
      <Button className="mt-3" variant="secondary" disabled={busy} onClick={() => void search()}>
        {busy ? t("residues.searching") : t("residues.search")}
      </Button>
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {t("residues.error", { reason: error })}
        </p>
      )}
      {rows !== null && rows.length === 0 && (
        <p className="mt-3 text-sm text-muted">{t("residues.none")}</p>
      )}
      {rows !== null && rows.length > 0 && (
        <ul className="mt-3 flex flex-col gap-3">
          {rows.map((r) => (
            <li key={r.path} className="text-sm">
              <div className="flex items-baseline justify-between gap-3">
                <span className="truncate" title={r.path}>
                  {r.name}
                </span>
                <span className="shrink-0 tabular-nums text-muted">
                  {formatBytes(r.bytes ?? 0, locale)}
                </span>
              </div>
              <p className="text-xs text-muted">
                {t(`residues.confidence.${r.confidence}`)} ·{" "}
                {r.ageDays == null
                  ? t("residues.ageUnknown")
                  : t("residues.age", { days: formatNumber(r.ageDays, locale) })}
              </p>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

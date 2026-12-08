import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ResidueDto as Residue } from "../bindings";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { useToast } from "../components/ui/Toast";
import { Button } from "../components/ui/Button";
import { formatBytes, formatNumber } from "../format";

const TOP = 10;

/** Pastas de dados que talvez sobraram de aplicativos desinstalados. Só mostra: é uma suposição. */
export function ResiduesPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [rows, setRows] = useState<Residue[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [only, setOnly] = useState<"all" | "medium">("all");
  const [all, setAll] = useState(false);
  const toast = useToast();

  const search = async () => {
    setBusy(true);
    setError(null);
    const r = await commands.residueCandidates();
    setBusy(false);
    if (r.status === "ok") setRows(r.data);
    else setError(r.error);
  };

  const filtered = (rows ?? [])
    .filter((r) => only === "all" || r.confidence === "medium")
    .sort((a, b) => (b.bytes ?? 0) - (a.bytes ?? 0));
  const shown = all ? filtered : filtered.slice(0, TOP);

  return (
    <section aria-labelledby="residuos" className="border-t border-border pt-6">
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
        <div className="mt-3 flex flex-col gap-3">
          <p className="max-w-2xl border-l-2 border-text pl-4 text-xs">
            {t("residues.reviewNote")}
          </p>
          <div className="max-w-xs">
            <SegmentedControl
              label={t("residues.filter")}
              options={[
                { value: "all", label: t("residues.filterAll") },
                { value: "medium", label: t("residues.filterMedium") },
              ]}
              value={only}
              onValueChange={setOnly}
            />
          </div>
        </div>
      )}
      {rows !== null && rows.length > 0 && (
        <ul className="mt-3 flex flex-col gap-3">
          {shown.map((r) => (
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
              <Button
                variant="ghost"
                className="mt-1 px-2 py-1 text-xs"
                aria-label={t("search.openFolderAria", { path: r.path })}
                onClick={() =>
                  void commands.openItemFolder(`${r.path}\\x`).then((res) => {
                    if (res.status === "error") toast("failure", res.error);
                  })
                }
              >
                {t("search.openFolder")}
              </Button>
            </li>
          ))}
        </ul>
      )}
      {rows !== null && filtered.length > TOP && (
        <Button className="mt-3" variant="ghost" onClick={() => setAll((v) => !v)}>
          {all
            ? t("residues.showTop", { count: TOP })
            : t("residues.showAll", { count: filtered.length })}
        </Button>
      )}
    </section>
  );
}

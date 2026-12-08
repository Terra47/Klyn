import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type AutoCleanDto as Cfg,
  type AutoCleanPreviewDto as Preview,
} from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { Select } from "../components/ui/Select";
import { Switch } from "../components/ui/Switch";
import { useToast } from "../components/ui/Toast";
import { formatBytes, formatCount } from "../format";
import { formatDate } from "./FileHitList";

/** Limpeza automática: programa o Windows para limpar pastas seguras com o Klyn fechado. */
/** Só as idades das categorias marcadas, em ordem fixa, para comparar com o que está salvo. */
function sortedAges(ages: Record<string, string>, cats: Set<string>) {
  return [...cats].sort().map((c) => [c, ages[c] ?? ""]);
}

const DOWNLOADS = "downloads";

export function AutoCleanPanel({ onChanged }: { onChanged: () => void }) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const toast = useToast();
  const [cfg, setCfg] = useState<Cfg | null>(null);
  const [enabled, setEnabled] = useState(false);
  const [every, setEvery] = useState("weekly");
  const [hour, setHour] = useState("12");
  const [age, setAge] = useState("7");
  const [cats, setCats] = useState<Set<string>>(new Set());
  const [custom, setCustom] = useState(false);
  const [ages, setAges] = useState<Record<string, string>>({});
  const [preview, setPreview] = useState<Preview[] | null>(null);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);

  const apply = useCallback((c: Cfg) => {
    setCfg(c);
    setEnabled(c.enabled);
    setEvery(c.every);
    setHour(String(c.hour ?? 12));
    setAge(String(c.minAgeDays ?? 7));
    setCats(new Set(c.categories));
    setCustom(c.custom);
    setAges(Object.fromEntries(c.ages.map((a) => [a.category, String(a.days ?? 7)])));
  }, []);

  useEffect(() => {
    void commands.autoCleanGet().then((r) => {
      if (r.status === "ok") apply(r.data);
    });
  }, [apply]);

  if (!cfg) return null;

  const dirty =
    enabled !== cfg.enabled ||
    every !== cfg.every ||
    Number(hour) !== cfg.hour ||
    Number(age) !== cfg.minAgeDays ||
    custom !== cfg.custom ||
    JSON.stringify(sortedAges(ages, cats)) !==
      JSON.stringify(
        sortedAges(Object.fromEntries(cfg.ages.map((a) => [a.category, String(a.days)])), cats),
      ) ||
    cats.size !== cfg.categories.length ||
    cfg.categories.some((c) => !cats.has(c));

  async function save() {
    setBusy(true);
    const r = await commands.autoCleanSet({
      enabled,
      every,
      hour: Number(hour),
      minAgeDays: Number(age),
      categories: [...cats],
      custom,
      ages: [...cats].map((c) => ({ category: c, days: Number(ages[c] ?? age) })),
    });
    setBusy(false);
    if (r.status === "ok") {
      apply(r.data);
      toast("success", t(r.data.enabled ? "autoClean.savedOn" : "autoClean.savedOff"));
    } else {
      toast("failure", t("autoClean.saveFailed", { reason: r.error }));
      const again = await commands.autoCleanGet();
      if (again.status === "ok") apply(again.data);
    }
  }

  async function showPreview() {
    setPreview(null);
    const r = await commands.autoCleanPreview();
    if (r.status === "ok") setPreview(r.data);
  }

  async function runNow() {
    setConfirm(false);
    setBusy(true);
    const r = await commands.autoCleanRunNow();
    setBusy(false);
    if (r.status === "ok") {
      toast(
        r.data.error ? "failure" : "success",
        r.data.error
          ? t("autoClean.runFailed", { reason: r.data.error })
          : t("autoClean.ran", {
              count: formatCount(r.data.moved ?? 0, locale),
              size: formatBytes(r.data.bytes ?? 0, locale),
            }),
      );
      setPreview(null);
      onChanged();
      const again = await commands.autoCleanGet();
      if (again.status === "ok") apply(again.data);
    } else toast("failure", t("autoClean.runFailed", { reason: r.error }));
  }

  const totalCount = (preview ?? []).reduce((n, p) => n + (p.count ?? 0), 0);
  const totalBytes = (preview ?? []).reduce((n, p) => n + (p.bytes ?? 0), 0);
  const totalRecent = (preview ?? []).reduce((n, p) => n + (p.skippedRecent ?? 0), 0);

  return (
    <section aria-labelledby="auto" className="border-t border-border pt-6">
      <h2 id="auto" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("autoClean.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("autoClean.intro")}</p>
      {!cfg.supported ? (
        <p className="mt-3 text-sm">{t("autoClean.unsupported")}</p>
      ) : (
        <div className="mt-4 flex flex-col gap-5">
          <Switch label={t("autoClean.enable")} checked={enabled} onCheckedChange={setEnabled} />
          <div className="grid gap-4 sm:grid-cols-3">
            <Select
              label={t("autoClean.every")}
              options={(["daily", "weekly", "monthly"] as const).map((e) => ({
                value: e,
                label: t(`autoClean.everyOptions.${e}`),
              }))}
              value={every}
              onValueChange={setEvery}
            />
            <Select
              label={t("autoClean.hour")}
              options={Array.from({ length: 24 }, (_, h) => ({
                value: String(h),
                label: `${String(h).padStart(2, "0")}:00`,
              }))}
              value={hour}
              onValueChange={setHour}
            />
            {!custom && (
              <Select
                label={t("autoClean.age")}
                options={(cfg.ageChoices ?? []).map((d) => ({
                  value: String(d),
                  label: t("autoClean.ageOption", { count: d }),
                }))}
                value={age}
                onValueChange={setAge}
              />
            )}
          </div>
          <div>
            <Switch label={t("autoClean.custom")} checked={custom} onCheckedChange={setCustom} />
            <p className="ml-8 mt-1 text-xs text-muted">{t("autoClean.customHint")}</p>
          </div>
          <fieldset>
            <legend className="text-sm text-muted">{t("autoClean.folders")}</legend>
            <div className="mt-2 flex flex-col gap-2">
              {cfg.allowedCategories.map((id) => (
                <div key={id}>
                  <Checkbox
                    label={t(`storage.cleanup.cat.${id}.name`)}
                    checked={cats.has(id)}
                    onCheckedChange={(v) =>
                      setCats((prev) => {
                        const next = new Set(prev);
                        if (v) next.add(id);
                        else next.delete(id);
                        return next;
                      })
                    }
                  />
                  <p className="ml-8 text-xs text-muted">{t(`storage.cleanup.cat.${id}.what`)}</p>
                  {id === DOWNLOADS && (
                    <p className="ml-8 mt-1 text-xs">{t("autoClean.downloadsWarning")}</p>
                  )}
                  {custom && cats.has(id) && (
                    <div className="ml-8 mt-2 max-w-xs">
                      <Select
                        label={t("autoClean.ageFor", { name: t(`storage.cleanup.cat.${id}.name`) })}
                        options={(cfg.ageChoices ?? [])
                          .filter((d): d is number => d !== null && (id !== DOWNLOADS || d >= 30))
                          .map((d) => ({
                            value: String(d),
                            label: t("autoClean.ageOption", { count: d }),
                          }))}
                        value={String(Math.max(Number(ages[id] ?? age), id === DOWNLOADS ? 30 : 0))}
                        onValueChange={(v) => setAges((prev) => ({ ...prev, [id]: v }))}
                      />
                    </div>
                  )}
                </div>
              ))}
            </div>
          </fieldset>
          <p className="text-xs text-muted">{t("autoClean.rules")}</p>
          {cfg.enabled && !cfg.taskInstalled && (
            <p role="alert" className="border-l-2 border-text pl-4 text-sm">
              {t("autoClean.taskMissing")}
            </p>
          )}
          <div className="flex flex-wrap items-center gap-3">
            <Button disabled={busy || !dirty} onClick={() => void save()}>
              {t("autoClean.save")}
            </Button>
            <Button variant="secondary" disabled={busy} onClick={() => void showPreview()}>
              {t("autoClean.preview")}
            </Button>
          </div>
          {preview && (
            <div>
              <p className="mb-2 text-xs text-muted">
                {t("autoClean.previewRule", {
                  days: cfg.minAgeDays,
                  recent: formatCount(totalRecent, locale),
                })}
              </p>
              <ul className="mb-3 flex flex-col gap-1 text-xs text-muted">
                {preview
                  .filter((p) => (p.count ?? 0) === 0)
                  .map((p) => (
                    <li key={p.category}>
                      {t(`storage.cleanup.cat.${p.category}.name`)}:{" "}
                      {t("autoClean.categoryNone", {
                        count: formatCount(p.skippedRecent ?? 0, locale),
                        days: cfg.minAgeDays,
                      })}
                    </li>
                  ))}
              </ul>
              {totalCount === 0 ? (
                <p className="text-sm">{t("autoClean.nothing")}</p>
              ) : (
                <>
                  <p className="text-sm">
                    {t("autoClean.wouldMove", {
                      count: formatCount(totalCount, locale),
                      size: formatBytes(totalBytes, locale),
                    })}
                  </p>
                  <ul className="mt-2 flex flex-col gap-3">
                    {preview
                      .filter((p) => (p.count ?? 0) > 0)
                      .map((p) => (
                        <li key={p.category}>
                          <p className="text-sm">
                            {t(`storage.cleanup.cat.${p.category}.name`)} ·{" "}
                            {t("storage.fileCount", { count: formatCount(p.count ?? 0, locale) })} ·{" "}
                            {formatBytes(p.bytes ?? 0, locale)}
                          </p>
                          {(p.skippedRecent ?? 0) > 0 && (
                            <p className="text-xs text-muted">
                              {t("autoClean.keptRecent", {
                                count: formatCount(p.skippedRecent ?? 0, locale),
                                days: cfg.minAgeDays,
                              })}
                            </p>
                          )}
                          <ul className="ml-4 list-disc text-xs text-muted">
                            {p.sample.map((s) => (
                              <li key={s} className="selectable truncate" title={s}>
                                {s}
                              </li>
                            ))}
                          </ul>
                        </li>
                      ))}
                  </ul>
                  <Button className="mt-3" disabled={busy} onClick={() => setConfirm(true)}>
                    {t("autoClean.runNow")}
                  </Button>
                </>
              )}
            </div>
          )}
        </div>
      )}
      {cfg.last && (
        <div className="mt-5 border-t border-border pt-4 text-sm">
          <p className="text-xs font-medium uppercase tracking-widest text-muted">
            {t("autoClean.lastTitle")}
          </p>
          <p className="mt-1">{formatDate(cfg.last.atMs, locale)}</p>
          <ul className="mt-1 flex flex-col gap-1">
            <li>
              {t("autoClean.lastMoved", {
                count: formatCount(cfg.last.moved ?? 0, locale),
                size: formatBytes(cfg.last.bytes ?? 0, locale),
              })}
            </li>
            <li className={(cfg.last.failed ?? 0) > 0 ? "" : "text-muted"}>
              {t("autoClean.lastFailed", { count: formatCount(cfg.last.failed ?? 0, locale) })}
            </li>
            <li className="text-muted">
              {t("autoClean.lastRecent", {
                count: formatCount(cfg.last.skippedRecent ?? 0, locale),
              })}
            </li>
          </ul>
          {cfg.last.error && <p className="mt-1 text-xs">{cfg.last.error}</p>}
          <p className="mt-1 text-xs text-muted">{t("autoClean.undo")}</p>
        </div>
      )}
      <ConfirmDialog
        open={confirm}
        onOpenChange={setConfirm}
        title={t("autoClean.confirmTitle")}
        description={t("autoClean.confirmText", {
          count: formatCount(totalCount, locale),
          size: formatBytes(totalBytes, locale),
        })}
        confirmLabel={t("autoClean.runNow")}
        cancelLabel={t("storage.cleanup.cancel")}
        onConfirm={() => void runNow()}
      />
    </section>
  );
}

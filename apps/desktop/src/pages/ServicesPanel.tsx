import { Fragment, useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type ServiceDto as Service } from "../bindings";
import { Button } from "../components/ui/Button";
import { Checkbox } from "../components/ui/Checkbox";
import { ConfirmDialog } from "../components/ui/ConfirmDialog";
import { Select } from "../components/ui/Select";
import { SearchField } from "../components/ui/SearchField";
import { useToast } from "../components/ui/Toast";
import { groupSessionServices } from "../lib/serviceGroups";
import { isLinux } from "../lib/platform";

const MODES = ["automatic", "manual", "disabled"] as const;

type Pending = { service: Service; mode: string };

export function ServicesPanel() {
  const { t } = useTranslation();
  const toast = useToast();
  const [services, setServices] = useState<Service[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [pending, setPending] = useState<Pending | null>(null);
  const [busy, setBusy] = useState(false);
  const [withRestorePoint, setWithRestorePoint] = useState(false);
  const [onlyRunning, setOnlyRunning] = useState(false);
  const [onlyAutomatic, setOnlyAutomatic] = useState(false);
  const [onlyChanged, setOnlyChanged] = useState(false);
  const [hideProtected, setHideProtected] = useState(false);
  const [open, setOpen] = useState<Set<string>>(new Set());

  const load = useCallback(async () => {
    const r = await commands.listServices();
    if (r.status === "ok") {
      setServices(r.data);
      setError(null);
    } else {
      setError(r.error);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!services) return [];
    return services.filter(
      (s) =>
        (!q || `${s.displayName} ${s.name}`.toLowerCase().includes(q)) &&
        (!onlyRunning || s.state === "running") &&
        (!onlyAutomatic || s.startMode === "automatic") &&
        (!onlyChanged || !!s.savedMode) &&
        (!hideProtected || s.verdict !== "deny"),
    );
  }, [services, query, onlyRunning, onlyAutomatic, onlyChanged, hideProtected]);
  const rows = useMemo(() => groupSessionServices(shown), [shown]);

  const report = (ok: boolean, detail: string | null | undefined, journaled: boolean) => {
    if (ok) {
      toast("success", t("services.changed") + (journaled ? "" : ` ${t("services.notJournaled")}`));
    } else {
      toast("failure", t("services.failed", { reason: detail ?? "" }));
    }
  };

  const run = async (action: () => ReturnType<typeof commands.setServiceStartMode>) => {
    setBusy(true);
    try {
      const r = await action();
      if (r.status === "error") report(false, r.error, true);
      else if (r.data.status === "succeeded") report(true, null, r.data.journaled);
      else report(false, r.data.detail ?? r.data.failure ?? r.data.status, r.data.journaled);
    } finally {
      setBusy(false);
      await load();
    }
  };

  const confirm = () => {
    if (!pending) return;
    const { service, mode } = pending;
    const wantsPoint = withRestorePoint && !isLinux();
    void run(async () => {
      if (wantsPoint) {
        // O usuário pediu a rede de segurança: se o ponto não for criado, nada é alterado.
        const p = await commands.createRestorePoint();
        if (p.status === "error" || p.data.status !== "succeeded") {
          const why = p.status === "error" ? p.error : (p.data.detail ?? p.data.failure ?? "");
          return {
            status: "error" as const,
            error: t("services.restorePointFailed", { reason: why }),
          };
        }
        toast("success", t("services.restorePointDone"));
      }
      return commands.setServiceStartMode(service.name, mode, service.verdict === "confirm");
    });
  };

  const reasonText = (code: string | null | undefined) =>
    code ? t(`services.reason.${code}`, { defaultValue: code }) : "";

  const serviceRow = (s: Service) => (
    <tr
      key={s.name}
      className={`border-t border-border align-top ${s.savedMode ? "bg-text/5" : ""}`}
    >
      <td className="py-1.5 pr-3">
        {s.displayName}
        <span className="block text-xs text-muted">{s.name}</span>
      </td>
      <td className="py-1.5 pr-3 text-muted">{t(`services.state.${s.state}`)}</td>
      <td className="py-1.5 pr-3">
        {s.startMode == null ? (
          <span className="text-muted">{t("cpu.unavailable")}</span>
        ) : s.verdict === "deny" ? (
          <span className="text-muted" title={reasonText(s.reason)}>
            {t(`services.mode.${s.startMode}`)} · {t("services.protected")}
          </span>
        ) : (
          <Select
            label={t("services.changeMode", { name: s.displayName })}
            hideLabel
            value={s.startMode}
            disabled={busy}
            options={MODES.map((m) => ({ value: m, label: t(`services.mode.${m}`) }))}
            onValueChange={(m) => {
              if (m !== s.startMode) setPending({ service: s, mode: m });
            }}
          />
        )}
        {s.startMode != null && s.verdict !== "deny" && (
          <span
            className="mt-1 inline-block rounded border border-border px-1.5 py-0.5 text-xs text-muted"
            title={t("services.uac")}
          >
            {t("services.needsAdmin")}
          </span>
        )}
      </td>
      <td className="py-1.5">
        {s.savedMode ? (
          <Button
            variant="secondary"
            className="px-2 py-1 text-xs"
            disabled={busy}
            onClick={() => void run(() => commands.restoreServiceStartMode(s.name))}
          >
            {t("services.restore", { mode: t(`services.mode.${s.savedMode}`) })}
          </Button>
        ) : (
          <span className="text-xs text-muted">-</span>
        )}
      </td>
    </tr>
  );

  return (
    <section aria-labelledby="servicos" className="border-t border-border pt-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 id="servicos" className="text-xs font-medium uppercase tracking-widest text-muted">
          {t("services.title")}
        </h2>
        <SearchField
          label={t("services.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="w-64"
        />
      </div>
      <p className="mt-2 text-xs text-muted">{t("services.intro")}</p>
      <div
        className="mt-3 flex flex-wrap gap-x-6 gap-y-2"
        role="group"
        aria-label={t("services.filters")}
      >
        <Checkbox
          label={t("services.fRunning")}
          checked={onlyRunning}
          onCheckedChange={setOnlyRunning}
        />
        <Checkbox
          label={t("services.fAutomatic")}
          checked={onlyAutomatic}
          onCheckedChange={setOnlyAutomatic}
        />
        <Checkbox
          label={t("services.fChanged")}
          checked={onlyChanged}
          onCheckedChange={setOnlyChanged}
        />
        <Checkbox
          label={t("services.fHideProtected")}
          checked={hideProtected}
          onCheckedChange={setHideProtected}
        />
      </div>
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {t("services.error", { reason: error })}
        </p>
      )}
      {services === null ? (
        <p className="mt-3 text-sm text-muted">{error ? "" : t("cpu.waiting")}</p>
      ) : (
        <div className="mt-3 max-h-[28rem] overflow-auto">
          <table className="w-full text-left text-sm">
            <thead className="sticky top-0 bg-surface">
              <tr className="text-xs text-muted">
                <th className="py-1 pr-3 font-medium">{t("services.colName")}</th>
                <th className="py-1 pr-3 font-medium">{t("services.colState")}</th>
                <th className="py-1 pr-3 font-medium">{t("services.colMode")}</th>
                <th className="py-1 font-medium">{t("services.colSaved")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) =>
                r.kind === "service" ? (
                  serviceRow(r.service)
                ) : (
                  <Fragment key={`g:${r.base}`}>
                    <tr className="border-t border-border align-top">
                      <td className="py-1.5 pr-3" colSpan={4}>
                        <button
                          className="text-left"
                          aria-expanded={open.has(r.base)}
                          onClick={() =>
                            setOpen((prev) => {
                              const next = new Set(prev);
                              if (next.has(r.base)) next.delete(r.base);
                              else next.add(r.base);
                              return next;
                            })
                          }
                        >
                          {open.has(r.base) ? "▾" : "▸"} {r.base}
                          <span className="ml-2 text-xs text-muted">
                            {t("services.sessionGroup", { count: r.members.length })}
                          </span>
                        </button>
                      </td>
                    </tr>
                    {open.has(r.base) && r.members.map((m) => serviceRow(m))}
                  </Fragment>
                ),
              )}
            </tbody>
          </table>
        </div>
      )}
      <p className="mt-3 text-xs text-muted">{t("services.uac")}</p>

      <ConfirmDialog
        open={pending !== null}
        onOpenChange={(o) => {
          if (!o) setPending(null);
          else setWithRestorePoint(false);
        }}
        danger={pending?.service.verdict === "confirm"}
        title={t("services.confirmTitle", { name: pending?.service.displayName ?? "" })}
        description={
          pending?.service.verdict === "confirm"
            ? t("services.confirmStrong", { reason: reasonText(pending.service.reason) })
            : t("services.confirmBody")
        }
        confirmLabel={t("services.apply")}
        cancelLabel={t("services.cancel")}
        onConfirm={confirm}
      >
        {!isLinux() && (
          <div className="mt-4">
            <Checkbox
              label={t("services.restorePointLabel")}
              checked={withRestorePoint}
              onCheckedChange={setWithRestorePoint}
            />
            <p className="mt-1 text-xs text-muted">{t("services.restorePointHelp")}</p>
          </div>
        )}
        <p className="mt-3 text-xs text-muted">
          {t("services.confirmDetail", {
            from: t(`services.mode.${pending?.service.startMode ?? "manual"}`),
            to: t(`services.mode.${pending?.mode ?? "manual"}`),
          })}
        </p>
      </ConfirmDialog>
    </section>
  );
}

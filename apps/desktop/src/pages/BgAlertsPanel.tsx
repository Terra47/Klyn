import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type BgAlertConfigDto, type BgAlertsDto } from "../bindings";
import { Button } from "../components/ui/Button";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Switch } from "../components/ui/Switch";
import { useToast } from "../components/ui/Toast";

const LIMITS = [75, 80, 85, 90, 95] as const;

function limitValue(v: number): string {
  return String((LIMITS as readonly number[]).includes(v) ? v : 90);
}

/** Alertas em segundo plano (Configurações): temperatura alta e disco com problema. Desligado por padrão. */
export function BgAlertsPanel() {
  const { t } = useTranslation();
  const toast = useToast();
  const [state, setState] = useState<BgAlertsDto | null>(null);

  useEffect(() => {
    void commands.bgAlertsGet().then((r) => {
      if (r.status === "ok") setState(r.data);
    });
  }, []);

  async function save(next: BgAlertConfigDto) {
    const r = await commands.bgAlertsSet(next);
    if (r.status === "ok") setState(r.data);
    else toast("failure", r.error);
  }

  if (!state || !state.supported) return null;
  const cfg = state.config;
  const options = LIMITS.map((v) => ({ value: String(v), label: `${v} °C` }));
  return (
    <section className="flex max-w-md flex-col gap-4 text-sm">
      <h2 className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("bgAlerts.title")}
      </h2>
      <p className="text-xs text-muted">{t("bgAlerts.intro")}</p>
      <div>
        <Switch
          label={t("bgAlerts.enable")}
          checked={cfg.enabled}
          onCheckedChange={(v) => void save({ ...cfg, enabled: v })}
        />
        <p className="ml-8 mt-1 text-xs text-muted">{t("bgAlerts.enableHelp")}</p>
      </div>
      <div className="flex flex-col gap-1.5">
        <span className="text-muted">{t("bgAlerts.cpuLimit")}</span>
        <SegmentedControl
          label={t("bgAlerts.cpuLimit")}
          options={options}
          value={limitValue(cfg.cpuTempLimit)}
          onValueChange={(v) => void save({ ...cfg, cpuTempLimit: Number(v) })}
        />
      </div>
      <div className="flex flex-col gap-1.5">
        <span className="text-muted">{t("bgAlerts.gpuLimit")}</span>
        <SegmentedControl
          label={t("bgAlerts.gpuLimit")}
          options={options}
          value={limitValue(cfg.gpuTempLimit)}
          onValueChange={(v) => void save({ ...cfg, gpuTempLimit: Number(v) })}
        />
      </div>
      <Switch
        label={t("bgAlerts.disk")}
        checked={cfg.diskHealth}
        onCheckedChange={(v) => void save({ ...cfg, diskHealth: v })}
      />
      <p className="text-xs text-muted">{t("bgAlerts.note")}</p>
      <div>
        <Button
          variant="secondary"
          onClick={() =>
            void commands
              .notifyWindows(t("bgAlerts.test.title"), t("bgAlerts.test.body"))
              .then((r) => {
                if (r.status === "error") toast("failure", r.error);
              })
          }
        >
          {t("bgAlerts.test.button")}
        </Button>
      </div>
    </section>
  );
}

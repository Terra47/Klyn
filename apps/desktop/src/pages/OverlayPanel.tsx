import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type OverlayConfigDto, type OverlayDto as Overlay } from "../bindings";
import { Checkbox } from "../components/ui/Checkbox";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Switch } from "../components/ui/Switch";
import { useToast } from "../components/ui/Toast";

const METRICS = ["cpu", "gpu", "ram", "cpuTemp", "gpuTemp"] as const;
const CORNERS = ["topLeft", "topRight", "bottomLeft", "bottomRight"] as const;

/** Ajustes do overlay próprio (Configurações): desligado por padrão. */
export function OverlayPanel() {
  const { t } = useTranslation();
  const toast = useToast();
  const [state, setState] = useState<Overlay | null>(null);

  useEffect(() => {
    void commands.overlayGet().then((r) => {
      if (r.status === "ok") setState(r.data);
    });
  }, []);

  async function save(next: OverlayConfigDto) {
    const r = await commands.overlaySet(next);
    if (r.status === "ok") setState(r.data);
    else toast("failure", r.error);
  }

  if (!state || !state.supported) return null;
  const cfg = state.config;
  return (
    <section className="flex max-w-md flex-col gap-4 text-sm">
      <h2 className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("overlay.title")}
      </h2>
      <p className="text-xs text-muted">{t("overlay.intro")}</p>
      <div>
        <Switch
          label={t("overlay.enable")}
          checked={cfg.enabled}
          onCheckedChange={(v) => void save({ ...cfg, enabled: v })}
        />
        <p className="ml-8 mt-1 text-xs text-muted">{t("overlay.enableHelp")}</p>
      </div>
      <p className="text-xs text-muted">{t("overlay.warning")}</p>
      <SegmentedControl
        label={t("overlay.corner")}
        options={CORNERS.map((c) => ({ value: c, label: t(`overlay.corners.${c}`) }))}
        value={
          (CORNERS as readonly string[]).includes(cfg.corner)
            ? (cfg.corner as (typeof CORNERS)[number])
            : "topRight"
        }
        onValueChange={(corner) => void save({ ...cfg, corner })}
      />
      <div className="flex flex-col gap-2">
        <span className="text-muted">{t("overlay.metrics")}</span>
        {METRICS.map((m) => (
          <Checkbox
            key={m}
            label={t(`overlay.rows.${m}`)}
            checked={cfg.metrics.includes(m)}
            onCheckedChange={(on) =>
              void save({
                ...cfg,
                metrics: on ? [...cfg.metrics, m] : cfg.metrics.filter((x) => x !== m),
              })
            }
          />
        ))}
      </div>
    </section>
  );
}

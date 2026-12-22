import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type OverlayConfigDto, type OverlayDto as Overlay } from "../bindings";
import { OverlayCard } from "../components/OverlayCard";
import { Checkbox } from "../components/ui/Checkbox";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Switch } from "../components/ui/Switch";
import { useToast } from "../components/ui/Toast";

const METRICS = ["fps", "cpu", "gpu", "ram", "cpuTemp", "gpuTemp"] as const;
const CORNERS = ["topLeft", "topRight", "bottomLeft", "bottomRight"] as const;
const LAYOUTS = ["detailed", "compact"] as const;
const TEXT_SIZES = ["small", "medium", "large"] as const;
const OPACITIES = [0, 45, 72, 90, 100] as const;
const MARGINS = [8, 16, 32, 64] as const;
const INTERVALS = [500, 1000, 2000] as const;

/** Valores de exemplo, só para a prévia (não são medidas deste computador). */
const EXAMPLE = { fps: 144, cpu: 42, gpu: 87, ram: 61, cpuTemp: 68, gpuTemp: 74 };

/** Dimensões da janela real, iguais às de `klyn_core::overlay::dimensions`. */
function previewSize(cfg: OverlayConfigDto) {
  const [font, line, width] =
    cfg.textSize === "small"
      ? [11, 16, 190]
      : cfg.textSize === "large"
        ? [14, 21, 250]
        : [12, 18, 215];
  const n = Math.max(cfg.metrics.length, 1);
  return cfg.layout === "compact"
    ? { w: n * font * 8.4 + 24, h: line + 12 }
    : { w: width, h: line * n + 12 };
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-muted">{label}</span>
      {children}
    </div>
  );
}

function pick<T extends string | number>(value: T, all: readonly T[], fallback: T): T {
  return all.includes(value) ? value : fallback;
}

/** Ajustes do overlay próprio (Configurações): desligado por padrão, com prévia. */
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
  const size = previewSize(cfg);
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

      <div className="flex flex-col gap-2">
        <span className="text-muted">{t("overlay.preview")}</span>
        <div
          className="flex min-h-24 items-start justify-start overflow-x-auto rounded-md border border-border p-4"
          style={{ background: "#2a2a2a" }}
        >
          <div style={{ width: size.w, height: size.h }}>
            <OverlayCard sample={EXAMPLE} style={cfg} />
          </div>
        </div>
        <p className="text-xs text-muted">{t("overlay.previewNote")}</p>
      </div>

      <Field label={t("overlay.layout")}>
        <SegmentedControl
          label={t("overlay.layout")}
          options={LAYOUTS.map((v) => ({ value: v, label: t(`overlay.layouts.${v}`) }))}
          value={pick(cfg.layout as (typeof LAYOUTS)[number], LAYOUTS, "detailed")}
          onValueChange={(layout) => void save({ ...cfg, layout })}
        />
      </Field>
      <Field label={t("overlay.textSize")}>
        <SegmentedControl
          label={t("overlay.textSize")}
          options={TEXT_SIZES.map((v) => ({ value: v, label: t(`overlay.textSizes.${v}`) }))}
          value={pick(cfg.textSize as (typeof TEXT_SIZES)[number], TEXT_SIZES, "medium")}
          onValueChange={(textSize) => void save({ ...cfg, textSize })}
        />
      </Field>
      <Field label={t("overlay.opacity")}>
        <SegmentedControl
          label={t("overlay.opacity")}
          options={OPACITIES.map((v) => ({ value: String(v), label: `${v}%` }))}
          value={String(pick(cfg.opacity as (typeof OPACITIES)[number], OPACITIES, 72))}
          onValueChange={(v) => void save({ ...cfg, opacity: Number(v) })}
        />
      </Field>
      <Field label={t("overlay.corner")}>
        <SegmentedControl
          label={t("overlay.corner")}
          options={CORNERS.map((c) => ({ value: c, label: t(`overlay.corners.${c}`) }))}
          value={pick(cfg.corner as (typeof CORNERS)[number], CORNERS, "topRight")}
          onValueChange={(corner) => void save({ ...cfg, corner })}
        />
      </Field>
      <Field label={t("overlay.margin")}>
        <SegmentedControl
          label={t("overlay.margin")}
          options={MARGINS.map((v) => ({ value: String(v), label: `${v} px` }))}
          value={String(pick(cfg.margin as (typeof MARGINS)[number], MARGINS, 16))}
          onValueChange={(v) => void save({ ...cfg, margin: Number(v) })}
        />
      </Field>
      <Field label={t("overlay.interval")}>
        <SegmentedControl
          label={t("overlay.interval")}
          options={INTERVALS.map((v) => ({ value: String(v), label: `${v / 1000} s` }))}
          value={String(pick(cfg.intervalMs as (typeof INTERVALS)[number], INTERVALS, 1000))}
          onValueChange={(v) => void save({ ...cfg, intervalMs: Number(v) })}
        />
      </Field>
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

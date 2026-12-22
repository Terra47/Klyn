import { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type MangoOptionsDto, type MangoStatusDto } from "../bindings";
import { Button } from "../components/ui/Button";
import { Select } from "../components/ui/Select";
import { Switch } from "../components/ui/Switch";

const POSITIONS = [
  "top-left",
  "top-center",
  "top-right",
  "bottom-left",
  "bottom-center",
  "bottom-right",
] as const;
const SIZES = [16, 20, 24, 28, 32];

export const DEFAULT_OPTIONS: MangoOptionsDto = {
  fps: true,
  frameTime: true,
  cpuUsage: true,
  cpuTemp: false,
  gpuUsage: true,
  gpuTemp: false,
  vram: true,
  ram: true,
  position: "top-left",
  fontSize: 20,
  startHidden: false,
};

type Flag = "fps" | "frameTime" | "cpuUsage" | "cpuTemp" | "gpuUsage" | "gpuTemp" | "vram" | "ram";
const FLAGS: Flag[] = [
  "fps",
  "frameTime",
  "cpuUsage",
  "cpuTemp",
  "gpuUsage",
  "gpuTemp",
  "vram",
  "ram",
];

/** MangoHud (Linux): detecta o programa e grava o MangoHud.conf a pedido. Sem overlay próprio. */
export function MangoHudPanel() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<MangoStatusDto | null>(null);
  const [options, setOptions] = useState<MangoOptionsDto>(DEFAULT_OPTIONS);
  const [preview, setPreview] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [message, setMessage] = useState<string | null>(null);

  const refreshPreview = async (next: MangoOptionsDto) => {
    const r = await commands.mangohudPreview(next);
    if (r.status === "ok") setPreview(r.data);
  };

  const update = (patch: Partial<MangoOptionsDto>) => {
    const next = { ...options, ...patch };
    setOptions(next);
    setMessage(null);
    void refreshPreview(next);
  };

  const check = async () => {
    setBusy(true);
    setError(null);
    const r = await commands.mangohudStatus();
    setBusy(false);
    if (r.status === "ok") {
      setStatus(r.data);
      void refreshPreview(options);
    } else setError(t("mangohud.error", { reason: r.error }));
  };

  const save = async () => {
    setBusy(true);
    setError(null);
    setMessage(null);
    const r = await commands.mangohudSave(options);
    setBusy(false);
    if (r.status === "ok") {
      setMessage(
        t("mangohud.saved", { path: r.data.path }) +
          (r.data.backup ? ` ${t("mangohud.backup", { path: r.data.backup })}` : ""),
      );
      const s = await commands.mangohudStatus();
      if (s.status === "ok") setStatus(s.data);
    } else setError(t("mangohud.saveError", { reason: r.error }));
  };

  const configState = status
    ? !status.configExists
      ? "none"
      : status.configIsKlyn
        ? "klyn"
        : "foreign"
    : null;

  return (
    <section aria-labelledby="mangohud" className="border-t border-border pt-6">
      <h2 id="mangohud" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("mangohud.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("mangohud.intro")}</p>
      <Button className="mt-3" variant="secondary" disabled={busy} onClick={() => void check()}>
        {busy && !status ? t("mangohud.checking") : t("mangohud.check")}
      </Button>
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {error}
        </p>
      )}
      {status && (
        <div className="mt-4 flex flex-col gap-4">
          <p className="text-sm">
            {status.binary
              ? t("mangohud.installed", { path: status.binary })
              : status.layerInstalled
                ? t("mangohud.layerOnly")
                : status.flatpakExtension
                  ? t("mangohud.flatpakOnly")
                  : t("mangohud.missing")}
          </p>
          <dl className="text-sm">
            <div className="flex justify-between gap-4 py-0.5">
              <dt className="text-muted">{t("mangohud.configFile")}</dt>
              <dd className="text-right">
                {status.configPath ?? "-"}
                {configState && ` (${t(`mangohud.configState.${configState}`)})`}
              </dd>
            </div>
          </dl>
          <fieldset className="flex flex-col gap-2">
            <legend className="mb-1 text-xs text-muted">{t("mangohud.show")}</legend>
            {FLAGS.map((f) => (
              <Switch
                key={f}
                label={t(`mangohud.${f}`)}
                checked={options[f]}
                onCheckedChange={(v) => update({ [f]: v })}
              />
            ))}
            <p className="text-xs text-muted">{t("mangohud.tempNote")}</p>
          </fieldset>
          <div className="flex flex-wrap gap-4">
            <Select
              label={t("mangohud.position")}
              value={options.position}
              onValueChange={(v) => update({ position: v })}
              options={POSITIONS.map((p) => ({ value: p, label: t(`mangohud.positions.${p}`) }))}
            />
            <Select
              label={t("mangohud.fontSize")}
              value={String(options.fontSize)}
              onValueChange={(v) => update({ fontSize: Number(v) })}
              options={SIZES.map((s) => ({ value: String(s), label: String(s) }))}
            />
          </div>
          <Switch
            label={t("mangohud.startHidden")}
            checked={options.startHidden}
            onCheckedChange={(v) => update({ startHidden: v })}
          />
          <div>
            <p className="text-xs text-muted">{t("mangohud.preview")}</p>
            <pre className="mt-1 max-h-48 overflow-auto rounded border border-border bg-surface-2 p-3 text-xs">
              {preview}
            </pre>
          </div>
          <div>
            <Button variant="secondary" disabled={busy} onClick={() => void save()}>
              {busy ? t("mangohud.saving") : t("mangohud.save")}
            </Button>
            {message && (
              <p role="status" className="mt-2 text-sm">
                {message}
              </p>
            )}
          </div>
          <p className="text-xs text-muted">{t("mangohud.use")}</p>
          <p className="text-xs text-muted">{t("mangohud.anticheat")}</p>
        </div>
      )}
    </section>
  );
}

import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type TemperatureDto, type TempReadingDto } from "../bindings";
import { Button } from "../components/ui/Button";
import { Disclosure, UnavailableNote } from "../components/ui/Page";
import { useSmoothedValues } from "../lib/smooth";

/** Intervalos entre varreduras: rápido quando as fontes são o driver da placa ou memória compartilhada;
 * o WMI leva centenas de milissegundos, então com ele não vale atualizar a cada 2 s. */
const FAST_MS = 2000;
const SLOW_MS = 5000;
const FAST_SOURCES = new Set(["nvml", "hwinfo", "msiAfterburner", "coreTemp"]);

function refreshMs(t: TemperatureDto | null): number {
  if (!t) return FAST_MS;
  const fast = (r: TempReadingDto | null | undefined) => !r || FAST_SOURCES.has(r.source);
  return fast(t.cpu) && fast(t.gpu) && (t.cpu || t.gpu) ? FAST_MS : SLOW_MS;
}

type Target = "cpu" | "gpu";

type SensorAppId =
  "hwinfo" | "libreHardwareMonitor" | "msiAfterburner" | "coreTemp" | "gpuZ" | "hwMonitor";

/** Programas de terceiros mais conhecidos; `reads` diz se o Klyn já lê os dados deles hoje. */
const SENSOR_APPS: { id: SensorAppId; reads: boolean }[] = [
  { id: "hwinfo", reads: true },
  { id: "libreHardwareMonitor", reads: true },
  { id: "msiAfterburner", reads: true },
  { id: "coreTemp", reads: true },
  { id: "gpuZ", reads: false },
  { id: "hwMonitor", reads: false },
];

function SensorGuide({ target, failed }: { target: Target; failed: TemperatureDto["sources"] }) {
  const { t } = useTranslation();
  const [error, setError] = useState(false);
  const open = async (tool: SensorAppId) => {
    setError(false);
    const r = await commands.openSensorPage(tool);
    if (r.status === "error") setError(true);
  };
  return (
    <Disclosure label={t("temperature.howTitle")}>
      <p>{t("temperature.guide.why")}</p>
      <ol className="mt-2 list-decimal pl-5">
        <li>{t("temperature.guide.step1")}</li>
        <li>{t(`temperature.guide.step2.${target}`)}</li>
        <li>{t("temperature.guide.step3")}</li>
      </ol>
      <p className="mt-3 font-medium">{t("temperature.guide.appsTitle")}</p>
      <ul className="mt-1 divide-y divide-border border-y border-border">
        {SENSOR_APPS.map((app) => (
          <li key={app.id} className="flex items-start justify-between gap-4 py-3">
            <div className="min-w-0">
              <p className="font-medium">
                {t(`temperature.apps.${app.id}.name`)}
                <span className="ml-2 text-xs font-normal text-muted">
                  {app.reads ? t("temperature.guide.klynReads") : t("temperature.guide.klynNotYet")}
                </span>
              </p>
              <p className="text-xs text-muted">{t(`temperature.apps.${app.id}.about`)}</p>
            </div>
            <Button variant="secondary" className="shrink-0" onClick={() => void open(app.id)}>
              {t("temperature.guide.openOfficial")}
            </Button>
          </li>
        ))}
      </ul>
      <p className="mt-2 text-xs text-muted">{t("temperature.guide.safety")}</p>
      <p className="mt-1 text-xs text-muted">{t("temperature.guide.note")}</p>
      {error && (
        <p role="alert" className="mt-2 text-xs">
          {t("temperature.guide.openError")}
        </p>
      )}
      {failed.length > 0 && (
        <p className="mt-2 font-mono text-xs">
          {failed
            .map((s) => `${t(`temperature.sources.${s.source}`)}: ${s.detail ?? ""}`)
            .join(" · ")}
        </p>
      )}
    </Disclosure>
  );
}

function Reading({
  target,
  reading,
  shown,
  temp,
}: {
  target: Target;
  reading: TempReadingDto | null;
  shown: number | null;
  temp: TemperatureDto;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const label = t(`temperature.${target}`);

  if (reading === null) {
    const failed = temp.sources.filter((s) => s.status === "failed");
    return (
      <div className="flex flex-col gap-2">
        <UnavailableNote
          title={t("temperature.unavailable", { target: label })}
          reason={t(`temperature.why.${target}`)}
        />
        <SensorGuide target={target} failed={failed} />
      </div>
    );
  }

  // Leitura aproximada porque as fontes melhores não responderam: diz quais, sem esconder.
  const missing = (["hwinfo", "msiAfterburner"] as const)
    .filter((id) => temp.sources.some((s) => s.source === id && s.status !== "read"))
    .map((id) => t(`temperature.sources.${id}`));
  const fallbackNote =
    reading.source === "acpi" && missing.length > 0
      ? t("temperature.fallback", { list: missing.join(", ") })
      : null;
  const value = shown ?? reading.celsius;
  if (value == null) return null;
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs font-medium uppercase tracking-widest text-muted">{label}</span>
      <span className="text-3xl font-semibold tabular-nums">
        {value.toLocaleString(locale, { maximumFractionDigits: 0 })} °C
      </span>
      {reading.level !== "normal" && (
        <span
          role="status"
          className={`w-fit border-b text-sm ${reading.level === "hot" ? "border-text font-semibold" : "border-border"}`}
        >
          {t(`temperature.level.${reading.level}`)}
        </span>
      )}
      <span className="text-xs text-muted">
        {t("temperature.source", { source: t(`temperature.sources.${reading.source}`) })}
        {reading.approximate && ` · ${t("temperature.approximate")}`}
        {fallbackNote && ` · ${fallbackNote}`}
      </span>
    </div>
  );
}

/**
 * Temperatura de CPU e GPU. Cada leitura mostra a fonte; sem leitura aparece o motivo e como
 * habilitar, nunca um número inventado. O Klyn só lê o que já existe no computador.
 */
export function TemperaturePanel() {
  const { t } = useTranslation();
  const [temp, setTemp] = useState<TemperatureDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    let timer = 0;
    // Cada leitura decide quando vem a próxima: rápido com driver/memória compartilhada, lento com WMI.
    const load = async () => {
      let next = SLOW_MS;
      if (!document.hidden) {
        const r = await commands.temperatures();
        if (!alive) return;
        if (r.status === "ok") {
          setTemp(r.data);
          setError(null);
          next = refreshMs(r.data);
        } else {
          setError(r.error);
        }
      }
      timer = window.setTimeout(() => void load(), next);
    };
    void load();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, []);

  const [cpuShown, gpuShown] = useSmoothedValues([
    temp?.cpu?.celsius ?? null,
    temp?.gpu?.celsius ?? null,
  ]);

  if (error) {
    return <UnavailableNote title={t("temperature.error")} reason={error} />;
  }
  if (temp === null) {
    return <p className="text-sm text-muted">{t("temperature.loading")}</p>;
  }
  return (
    <div className="grid gap-8 sm:grid-cols-2">
      <Reading target="cpu" reading={temp.cpu ?? null} shown={cpuShown ?? null} temp={temp} />
      <Reading target="gpu" reading={temp.gpu ?? null} shown={gpuShown ?? null} temp={temp} />
    </div>
  );
}

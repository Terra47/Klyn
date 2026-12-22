import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type GpuProcessesDto } from "../bindings";
import { formatBytes, formatNumber } from "../format";

/** Intervalo entre leituras; a porcentagem é calculada entre duas leituras seguidas. */
const GPU_PROC_MS = 2000;

/** Quem está usando a GPU e a memória de vídeo (Windows: contadores do PDH; Linux: fdinfo do DRM). */
export function GpuProcessesPanel() {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [data, setData] = useState<GpuProcessesDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    let timer = 0;
    const load = async () => {
      if (!document.hidden) {
        const r = await commands.gpuProcesses();
        if (!alive) return;
        if (r.status === "ok") {
          setData(r.data);
          setError(null);
        } else setError(r.error);
      }
      timer = window.setTimeout(() => void load(), GPU_PROC_MS);
    };
    void load();
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, []);

  return (
    <section aria-labelledby="gpu-processos" className="border-t border-border pt-6">
      <h2 id="gpu-processos" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("gpuProcesses.title")}
      </h2>
      {error && (
        <p role="alert" className="mt-3 text-sm">
          {t("gpuProcesses.error", { reason: error })}
        </p>
      )}
      {!error && !data && <p className="mt-3 text-sm text-muted">{t("gpuProcesses.loading")}</p>}
      {data && data.processes.length === 0 && (
        <p className="mt-3 text-sm text-muted">{t("gpuProcesses.none")}</p>
      )}
      {data && data.processes.length > 0 && (
        <table className="mt-3 w-full text-sm">
          <caption className="sr-only">{t("gpuProcesses.title")}</caption>
          <thead>
            <tr className="text-left text-xs text-muted">
              <th scope="col" className="py-1 font-normal">
                {t("gpuProcesses.process")}
              </th>
              <th scope="col" className="py-1 text-right font-normal">
                {t("gpuProcesses.gpu")}
              </th>
              <th scope="col" className="py-1 text-right font-normal">
                {t("gpuProcesses.vram")}
              </th>
            </tr>
          </thead>
          <tbody>
            {data.processes.map((p) => (
              <tr key={p.pid} className="border-t border-border">
                <td className="py-1">
                  {p.name || "-"} <span className="text-muted">({p.pid})</span>
                </td>
                <td className="py-1 text-right">
                  {p.utilizationPercent == null
                    ? data.measuring
                      ? t("gpuProcesses.measuring")
                      : "-"
                    : `${formatNumber(p.utilizationPercent, locale)}%`}
                </td>
                <td className="py-1 text-right">
                  {p.vramBytes == null ? "-" : formatBytes(p.vramBytes, locale)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {data && data.denied > 0 && (
        <p className="mt-2 text-xs text-muted">
          {t("gpuProcesses.denied", { count: data.denied })}
        </p>
      )}
      <p className="mt-3 text-xs text-muted">{t("gpuProcesses.footnote")}</p>
    </section>
  );
}

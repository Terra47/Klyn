import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

export const OVERLAY_EVENT = "klyn-overlay-sample";

type Payload = {
  cpu: number | null;
  gpu: number | null;
  ram: number | null;
  cpuTemp: number | null;
  gpuTemp: number | null;
  metrics: string[];
};

const UNITS: Record<string, string> = {
  cpu: "%",
  gpu: "%",
  ram: "%",
  cpuTemp: "°C",
  gpuTemp: "°C",
};

/** Conteúdo da janela do overlay: texto preto, branco e cinza, sem animação nem efeitos. */
export function OverlayView() {
  const { t } = useTranslation();
  const [p, setP] = useState<Payload | null>(null);

  useEffect(() => {
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
    let off: (() => void) | undefined;
    void listen<Payload>(OVERLAY_EVENT, (e) => setP(e.payload)).then((u) => {
      off = u;
    });
    return () => off?.();
  }, []);

  return (
    <div
      className="inline-block min-w-full rounded-md px-3 py-1.5 font-mono text-xs leading-[18px]"
      style={{ background: "rgba(0, 0, 0, 0.72)", color: "#fff" }}
    >
      {(p?.metrics ?? []).map((m) => {
        const v = (p as Payload)[m as keyof Payload] as number | null;
        return (
          <div key={m} className="flex justify-between gap-4">
            <span style={{ color: "#a3a3a3" }}>{t(`overlay.rows.${m}`)}</span>
            <span>{typeof v === "number" ? `${Math.round(v)} ${UNITS[m]}` : "-"}</span>
          </div>
        );
      })}
    </div>
  );
}

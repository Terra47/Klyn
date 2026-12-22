import { useTranslation } from "react-i18next";

export type OverlaySample = {
  fps?: number | null;
  cpu: number | null;
  gpu: number | null;
  ram: number | null;
  cpuTemp: number | null;
  gpuTemp: number | null;
};

export type OverlayStyle = {
  metrics: string[];
  layout: string;
  textSize: string;
  opacity: number;
};

const UNITS: Record<string, string> = {
  fps: "FPS",
  cpu: "%",
  gpu: "%",
  ram: "%",
  cpuTemp: "°C",
  gpuTemp: "°C",
};

/** Mesmas medidas que `klyn_core::overlay::dimensions` usa para o tamanho da janela. */
const SIZES: Record<string, { font: number; line: number }> = {
  small: { font: 11, line: 16 },
  medium: { font: 12, line: 18 },
  large: { font: 14, line: 21 },
};

/** Desenho do overlay: usado na janela real e na prévia das Configurações. Só preto, branco e cinza. */
export function OverlayCard({
  sample,
  style,
}: {
  sample: OverlaySample | null;
  style: OverlayStyle;
}) {
  const { t } = useTranslation();
  const size = SIZES[style.textSize] ?? { font: 12, line: 18 };
  const compact = style.layout === "compact";
  const text = (m: string) => {
    const v = sample?.[m as keyof OverlaySample];
    return typeof v === "number" ? `${Math.round(v)} ${UNITS[m]}` : "-";
  };
  return (
    <div
      className={`box-border flex h-full w-full overflow-hidden rounded-md px-3 py-1.5 font-mono ${
        compact ? "flex-row items-center justify-between gap-3" : "flex-col"
      }`}
      style={{
        background: `rgba(0, 0, 0, ${style.opacity / 100})`,
        color: "#fff",
        fontSize: size.font,
        lineHeight: `${size.line}px`,
      }}
    >
      {style.metrics.map((m) => (
        <div
          key={m}
          className={`whitespace-nowrap ${compact ? "flex gap-1" : "flex justify-between gap-4"}`}
        >
          <span style={{ color: "#a3a3a3" }}>{t(`overlay.rows.${m}`)}</span>
          <span>{text(m)}</span>
        </div>
      ))}
    </div>
  );
}

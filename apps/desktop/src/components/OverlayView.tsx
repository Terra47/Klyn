import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { OverlayCard, type OverlaySample, type OverlayStyle } from "./OverlayCard";

export const OVERLAY_EVENT = "klyn-overlay-sample";

type Payload = OverlaySample & OverlayStyle;

/** Conteúdo da janela do overlay: recebe as medidas e o estilo da janela principal, sem animação. */
export function OverlayView() {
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

  if (!p) return null;
  return <OverlayCard sample={p} style={p} />;
}

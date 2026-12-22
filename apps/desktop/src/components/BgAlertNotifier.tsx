import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";

export const BG_ALERT_EVENT = "klyn-bg-alert";

type Payload = { kind: string; subject: string | null; value: number | null; limit: number | null };

/** Mostra como notificação do sistema os avisos de temperatura e disco que o Klyn gera em segundo plano. */
export function BgAlertNotifier() {
  const { t } = useTranslation();
  const tRef = useRef(t);
  tRef.current = t;

  useEffect(() => {
    let off: (() => void) | undefined;
    void listen<Payload>(BG_ALERT_EVENT, (e) => {
      const a = e.payload;
      const tt = tRef.current;
      const vars = {
        subject: a.subject ?? "",
        value: Math.round(a.value ?? 0),
        limit: Math.round(a.limit ?? 0),
      };
      void commands.notifyWindows(
        tt(`bgAlerts.events.${a.kind}.title`, vars),
        tt(`bgAlerts.events.${a.kind}.body`, vars),
      );
    }).then((u) => {
      off = u;
    });
    return () => off?.();
  }, []);

  return null;
}

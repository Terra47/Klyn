import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { commands, type FocusDto_Serialize as FocusDto } from "../bindings";

export const FOCUS_EVENT = "klyn-focus-changed";

/** Estado do Modo Foco: atualiza quando o vigia liga ou desliga a sessão sozinho. */
export function useFocus() {
  const [focus, setFocus] = useState<FocusDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    const r = await commands.focusGet();
    if (r.status === "ok") setFocus(r.data);
  }, []);

  useEffect(() => {
    void reload();
    let off: (() => void) | undefined;
    void listen(FOCUS_EVENT, () => void reload()).then((u) => {
      off = u;
    });
    return () => off?.();
  }, [reload]);

  const start = useCallback(async () => {
    setError(null);
    const r = await commands.focusStart();
    if (r.status === "ok") setFocus(r.data);
    else setError(r.error);
  }, []);

  const stop = useCallback(async () => {
    setError(null);
    const r = await commands.focusStop();
    if (r.status === "error") setError(r.error);
    await reload();
  }, [reload]);

  return { focus, error, reload, start, stop, setFocus };
}

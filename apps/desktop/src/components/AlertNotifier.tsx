import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { AlertTracker, alertsEnabled } from "../lib/alerts";
import { useSnapshot } from "../lib/snapshot";

/**
 * Envia um aviso do sistema quando um achado do Painel surge, se a pessoa ligou os avisos.
 * Usa só os achados que o núcleo já calcula (regras e limites mostrados no Painel).
 */
export function AlertNotifier() {
  const { t } = useTranslation();
  const { snapshot } = useSnapshot();
  const tracker = useRef(new AlertTracker());
  const tRef = useRef(t);
  tRef.current = t;

  useEffect(() => {
    if (!snapshot) return;
    if (!alertsEnabled()) {
      // Com os avisos desligados nada é lembrado: ao ligar, o que já está ativo avisa uma vez.
      tracker.current = new AlertTracker();
      return;
    }
    const due = tracker.current.next(snapshot.findings, snapshot.timestampMs ?? Date.now());
    for (const f of due) {
      const tt = tRef.current;
      const title = tt(`findings.${f.kind}`, { subject: f.subject ?? "" });
      const body = tt("findings.rule", {
        value: Math.round(f.value ?? 0),
        threshold: Math.round(f.threshold ?? 0),
      });
      void commands.notifyWindows(title, body);
    }
  }, [snapshot]);

  return null;
}

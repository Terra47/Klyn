import type { FindingDto_Deserialize as Finding } from "../bindings";

const STORAGE_KEY = "klyn.alerts";

/** Avisos do sistema para os achados do Painel. Desligados até a pessoa ligar nas Configurações. */
export function alertsEnabled(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === "on";
  } catch {
    return false;
  }
}

export function setAlertsEnabled(on: boolean): void {
  try {
    localStorage.setItem(STORAGE_KEY, on ? "on" : "off");
  } catch {
    // preferência não persistida
  }
}

/** Chave estável de um achado: a regra e, nos discos, o volume. */
export function findingKey(f: Pick<Finding, "kind" | "subject">): string {
  return `${f.kind}:${f.subject ?? ""}`;
}

/** Depois de avisado, o mesmo achado só avisa de novo se sumir e voltar, ou após este tempo. */
export const REMIND_MS = 6 * 60 * 60 * 1000;

/**
 * Decide quais achados merecem um aviso agora. Cada achado avisa uma vez ao surgir; enquanto
 * continuar ativo não repete (exceto depois de `REMIND_MS`); quando some, o próximo surgimento
 * avisa de novo. Lógica pura: quem envia a notificação fica fora.
 */
export class AlertTracker {
  private notifiedAt = new Map<string, number>();

  next(findings: readonly Finding[], nowMs: number): Finding[] {
    const active = new Set(findings.map(findingKey));
    for (const key of this.notifiedAt.keys()) {
      if (!active.has(key)) this.notifiedAt.delete(key);
    }
    const due: Finding[] = [];
    for (const f of findings) {
      const key = findingKey(f);
      const last = this.notifiedAt.get(key);
      if (last === undefined || nowMs - last >= REMIND_MS) {
        this.notifiedAt.set(key, nowMs);
        due.push(f);
      }
    }
    return due;
  }
}

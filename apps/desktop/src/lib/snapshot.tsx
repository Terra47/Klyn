import { Channel } from "@tauri-apps/api/core";
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { commands, type Snapshot_Deserialize as Snapshot } from "../bindings";
import type { QuadrantId } from "../brand/pieces";

/** Pontos mantidos nos gráficos (1 por segundo com a janela visível). */
const HISTORY_POINTS = 130;

export type History = {
  times: number[];
  cpu: Array<number | null>;
  memory: Array<number | null>;
  gpu: Array<number | null>;
};

const EMPTY_HISTORY: History = { times: [], cpu: [], memory: [], gpu: [] };

function push<T>(list: T[], item: T): T[] {
  const next = [...list, item];
  return next.length > HISTORY_POINTS ? next.slice(next.length - HISTORY_POINTS) : next;
}

type SnapshotState = {
  snapshot: Snapshot | null;
  history: History;
  /** Erro ao abrir a transmissão de amostras. */
  error: string | null;
};

/** Espera antes de tentar abrir a transmissão de novo depois de uma falha. */
const RETRY_MS = 3000;

const Ctx = createContext<SnapshotState>({ snapshot: null, history: EMPTY_HISTORY, error: null });

/**
 * Uma única transmissão de amostras do núcleo, compartilhada pelo Painel, pelo Desempenho e pela intro.
 * Fica na raiz do app: assim as telas não reabrem a leitura ao trocar de página e o histórico dos gráficos continua.
 */
export function SnapshotProvider({ children }: { children: ReactNode }) {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [history, setHistory] = useState<History>(EMPTY_HISTORY);
  const [error, setError] = useState<string | null>(null);
  // Se a transmissão cair, tenta de novo sozinha; o erro some assim que chega uma leitura.
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let retry: number | undefined;
    const channel = new Channel<Snapshot>();
    channel.onmessage = (next) => {
      setError(null);
      setSnapshot(next);
      const at = (next.timestampMs ?? Date.now()) / 1000;
      setHistory((h) => ({
        times: push(h.times, at),
        cpu: push(h.cpu, next.cpu.value ?? null),
        memory: push(h.memory, next.memory.usedPercent.value ?? null),
        // A GPU é lida a cada ~3 s; entre leituras repete-se a última.
        gpu: push(h.gpu, next.gpu?.utilization.value ?? null),
      }));
    };
    void commands.streamSnapshot(channel).then((result) => {
      if (result.status === "error") {
        setError(result.error);
        retry = window.setTimeout(() => setAttempt((n) => n + 1), RETRY_MS);
      }
    });
    return () => window.clearTimeout(retry);
    // O canal é fechado pelo Rust quando a janela some; nada a cancelar aqui.
  }, [attempt]);

  // Reduz a amostragem quando a janela não está visível.
  useEffect(() => {
    const report = () => void commands.setWindowVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", report);
    return () => document.removeEventListener("visibilitychange", report);
  }, []);

  const value = useMemo(() => ({ snapshot, history, error }), [snapshot, history, error]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useSnapshot(): SnapshotState {
  return useContext(Ctx);
}

/** Percentual de uso de cada quadrante do disco; null quando a leitura não existe neste computador. */
export type QuadrantValues = Record<QuadrantId, number | null>;

export const NO_VALUES: QuadrantValues = { cpu: null, memory: null, gpu: null, disk: null };

function finite(v: number | null | undefined): number | null {
  return typeof v === "number" && Number.isFinite(v) ? v : null;
}

/**
 * Os quatro números do disco, nos mesmos termos que o resto do app usa:
 * CPU total, memória em uso, motor de GPU mais usado e ocupação do disco do sistema.
 */
export function quadrantValues(snapshot: Snapshot | null): QuadrantValues {
  if (!snapshot) return NO_VALUES;
  const system = snapshot.volumes.find((v) => v.isSystem);
  return {
    cpu: finite(snapshot.cpu.value),
    memory: finite(snapshot.memory.usedPercent.value),
    gpu: finite(snapshot.gpu?.utilization.value),
    disk: finite(system?.usedPercent),
  };
}

/**
 * A intro pode fechar quando as leituras reais chegaram. A GPU é lida a cada ~3 s, então ela
 * pode demorar um pouco mais: quem decide quanto esperar é a intro (com um limite curto).
 */
export function readingsReady(snapshot: Snapshot | null, includeGpu: boolean): boolean {
  if (!snapshot) return false;
  const v = quadrantValues(snapshot);
  const base = v.cpu !== null || v.memory !== null;
  if (!base) return false;
  return includeGpu ? snapshot.gpu != null : true;
}

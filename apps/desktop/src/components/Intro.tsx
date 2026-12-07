import { useEffect, useRef, useState } from "react";
import { PIECES, QUADRANTS } from "../brand/pieces";
import {
  READINGS_TIMEOUT,
  MIN_SHRINK,
  SHORT_MIN_SHRINK,
  SHORT_START,
  frame,
  type Frame,
} from "../brand/intro";
import { effectiveIntroMode } from "../lib/introSetting";
import { finishIntro, introLog, useIntroActive } from "../lib/introState";
import { quadrantValues, useSnapshot } from "../lib/snapshot";

/** Espera extra, só pela GPU (lida a cada ~3 s e, em alguns PCs, nunca disponível). */
const GPU_GRACE = 1.5;

type Target = { cx: number; cy: number; size: number };

function measureTarget(): Target {
  const el = document.getElementById("klyn-disc");
  const r = el?.getBoundingClientRect();
  if (r && r.width > 0)
    return { cx: r.left + r.width / 2, cy: r.top + r.height / 2, size: r.width };
  return { cx: window.innerWidth / 2, cy: window.innerHeight / 2, size: 380 };
}

/**
 * Abertura do app. Roda sobre o Painel e termina entregando o disco no lugar exato dele.
 * Os valores do encolher são as leituras reais do momento: se a máquina está em 30 % de memória,
 * o disco chega em 30 %, sem salto ao entrar no Painel.
 */
export function Intro() {
  const active = useIntroActive();
  const { snapshot } = useSnapshot();
  const latest = useRef(snapshot);
  latest.current = snapshot;
  const [view, setView] = useState<{ f: Frame; target: Target } | null>(null);
  const short = useRef(effectiveIntroMode() === "short").current;

  useEffect(() => {
    if (!active) return;
    const startOffset = short ? SHORT_START : 0;
    const minShrink = short ? SHORT_MIN_SHRINK : MIN_SHRINK;
    const startedAt = performance.now();
    introLog.started ??= startedAt;
    let shrinkAt: number | null = null;
    let raf = 0;

    // A intro é obrigatória: não há como pular. Teclas não chegam ao app que está por baixo
    // (a janela continua podendo ser fechada pelo sistema, com Alt+F4 ou pelo botão de fechar).
    const block = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", block, true);

    const tick = (now: number) => {
      const t = (now - startedAt) / 1000 + startOffset;
      const snap = latest.current;
      if (shrinkAt === null && t >= minShrink) {
        const base =
          snap !== null &&
          (quadrantValues(snap).cpu !== null || quadrantValues(snap).memory !== null);
        const gpuOk = snap?.gpu != null || t >= minShrink + GPU_GRACE;
        if ((base && gpuOk) || t >= minShrink + READINGS_TIMEOUT) shrinkAt = t;
      }
      const values = quadrantValues(snap);
      const fractions = QUADRANTS.map(({ id }) => {
        const v = values[id];
        return v === null ? null : Math.min(100, Math.max(0, v)) / 100;
      });
      const f = frame({ t, shrinkAt: shrinkAt ?? 1e9, fractions, short });
      if (f.done) {
        finishIntro();
        return;
      }
      setView({ f, target: measureTarget() });
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("keydown", block, true);
    };
  }, [active, short]);

  if (!active || !view) {
    return active ? <div className="fixed inset-0 z-50 bg-bg" aria-hidden /> : null;
  }
  const { f, target } = view;
  const cx = window.innerWidth / 2 + (target.cx - window.innerWidth / 2) * f.slide;
  const cy = window.innerHeight / 2 + (target.cy - window.innerHeight / 2) * f.slide;
  const values = quadrantValues(latest.current);

  return (
    <div
      className="fixed inset-0 z-50"
      aria-hidden
      style={{ pointerEvents: f.backdrop > 0.02 ? "auto" : "none" }}
    >
      <div className="absolute inset-0 bg-bg" style={{ opacity: f.backdrop }} />
      <svg
        viewBox="4 4 56 56"
        width={target.size}
        height={target.size}
        style={{
          position: "absolute",
          left: cx - target.size / 2,
          top: cy - target.size / 2,
          overflow: "visible",
        }}
      >
        {QUADRANTS.map(({ id, piece }, k) => {
          const p = PIECES[piece];
          const pf = f.pieces[k];
          if (!p || !pf) return null;
          return (
            <g key={id}>
              <path
                d={p.d}
                fill="var(--color-surface-2)"
                stroke="var(--color-border)"
                strokeWidth={0.14}
                strokeDasharray={values[id] === null ? "0.8 0.6" : undefined}
                opacity={pf.fillOpacity}
              />
              <path
                d={p.d}
                fill="var(--color-text)"
                opacity={pf.fillOpacity}
                style={{
                  transformBox: "view-box",
                  transformOrigin: `${p.apex[0]}px ${p.apex[1]}px`,
                  transform: `scale(${pf.fillScale})`,
                }}
              />
              <path
                d={p.outline}
                pathLength={1}
                fill="none"
                stroke="var(--color-text)"
                strokeWidth={0.5}
                strokeLinejoin="round"
                strokeLinecap="round"
                strokeDasharray={`${pf.stroke} 1.02`}
                opacity={pf.strokeOpacity}
              />
            </g>
          );
        })}
      </svg>
      <div
        className="absolute inset-x-0 text-center text-[2.5rem] font-semibold text-text"
        style={{
          top: cy + target.size / 2 + 36,
          opacity: f.wordOpacity,
          letterSpacing: `${f.wordSpacing}em`,
          paddingLeft: `${f.wordSpacing}em`,
        }}
      >
        KLYN
      </div>
    </div>
  );
}

// Teste de ponta a ponta da abertura no app REAL (WebView2), via protocolo de depuração.
// Uso: node scripts/desktop/e2e-intro.mjs <porta> <pasta-de-saída>
// Confere que a intro rodou, terminou e entregou o disco do Painel, e guarda quadros (PNG) como prova.
import { mkdirSync, writeFileSync } from "node:fs";

const [port = "9222", out = "e2e-intro"] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function findPage() {
  for (let i = 0; i < 120; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const page = list.find((t) => t.type === "page" && t.webSocketDebuggerUrl);
      if (page) return page;
    } catch {
      // o app ainda está abrindo
    }
    await sleep(500);
  }
  throw new Error("a janela do Klyn não expôs a página de depuração em 60 s");
}

const page = await findPage();
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => {
  ws.onopen = res;
  ws.onerror = () => rej(new Error("falha ao conectar no protocolo de depuração"));
});
let nextId = 1;
const pending = new Map();
ws.onmessage = (ev) => {
  const msg = JSON.parse(ev.data);
  if (msg.id && pending.has(msg.id)) {
    pending.get(msg.id)(msg);
    pending.delete(msg.id);
  }
};
const send = (method, params = {}) =>
  new Promise((res) => {
    const id = nextId++;
    pending.set(id, res);
    ws.send(JSON.stringify({ id, method, params }));
  });
const evalJs = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, returnByValue: true });
  return r.result?.result?.value;
};

const probe = `JSON.stringify({
  log: window.__klynIntro ?? null,
  now: performance.now(),
  overlay: !!document.querySelector('.fixed.inset-0.z-50'),
  disc: (() => { const d = document.getElementById('klyn-disc'); return d ? getComputedStyle(d).opacity : null; })(),
  reduced: matchMedia('(prefers-reduced-motion: reduce)').matches,
  title: document.title
})`;

const samples = [];
for (let i = 0; i < 50; i++) {
  const raw = await evalJs(probe);
  const s = raw ? JSON.parse(raw) : null;
  samples.push(s);
  const shot = await send("Page.captureScreenshot", { format: "png" });
  if (shot.result?.data) writeFileSync(`${out}/f-${String(i).padStart(2, "0")}.png`, Buffer.from(shot.result.data, "base64"));
  if (s?.log?.finished != null && !s.overlay && s.disc === "1") break;
  await sleep(500);
}
writeFileSync(`${out}/samples.json`, JSON.stringify(samples, null, 1));
ws.close();

const last = samples.at(-1);
const seenOverlay = samples.some((s) => s?.overlay);
const errors = [];
if (!last?.log) errors.push("window.__klynIntro não existe: o app novo não carregou");
else {
  if (last.log.mode !== "full") errors.push(`modo da intro = ${last.log.mode} (esperado: full)`);
  if (last.log.started == null) errors.push("a intro nunca começou");
  if (last.log.finished == null) errors.push("a intro não terminou a tempo");
}
if (last?.overlay) errors.push("a cobertura da intro continua na tela");
if (last?.disc !== "1") errors.push(`o disco do Painel não ficou visível (opacidade ${last?.disc})`);
console.log(`prefers-reduced-motion = ${last?.reduced}; cobertura vista durante a coleta: ${seenOverlay}`);
console.log(JSON.stringify(last?.log));
if (errors.length) {
  console.error("FALHOU:\n- " + errors.join("\n- "));
  process.exit(1);
}
console.log("intro ok: rodou, terminou e entregou o disco do Painel");

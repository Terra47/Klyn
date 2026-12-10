import { invoke, Channel } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./styles.css";
import { MARK_PATHS, mountDisk, type DiskPhase } from "./disk";
import { playIntro, type Intro } from "./intro";
import { mountSettings, type OpenBehavior } from "./settings";
import {
  actionLabel,
  failureText,
  formatCheckedAt,
  formatDate,
  formatEta,
  formatMb,
  mbNumber,
  platformName,
  primaryAction,
  speedOf,
  STAGE_TITLE,
  toCmdError,
  verificationText,
  type Action,
  type LocalStatus,
  type NewsItem,
  type Stage,
  type UpdateStatus,
} from "./state";

const STAGE_W = 1180;
const STAGE_H = 720;
/** Cada etapa fica na tela por pelo menos este tempo, para dar para ler. */
const STAGE_MIN_MS = 700;

type Mode = "loading" | "idle" | "offline" | "working" | "checking-files";

interface Notice {
  lead: string;
  text: string;
}

interface Model {
  mode: Mode;
  status: UpdateStatus | null;
  local: LocalStatus | null;
  notice: Notice | null;
  stage: Stage;
  received: number;
  total: number;
  samples: { t: number; bytes: number }[];
  openBehavior: OpenBehavior;
  /** Segundos que faltam para abrir o Klyn sozinho; `null` quando não há contagem. */
  auto: number | null;
}

const model: Model = {
  mode: "loading",
  status: null,
  local: null,
  notice: null,
  stage: "download",
  received: 0,
  total: 0,
  samples: [],
  openBehavior: "stay",
  auto: null,
};

function byId(id: string): HTMLElement {
  const node = document.getElementById(id);
  if (!node) throw new Error(`elemento #${id} não existe`);
  return node;
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  text?: string,
  className?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function button(
  label: string,
  onClick: () => void,
  className?: string,
): HTMLButtonElement {
  const b = el("button", label, className);
  b.type = "button";
  b.onclick = onClick;
  return b;
}

const stage = byId("stage");
const reducedMotion = window.matchMedia(
  "(prefers-reduced-motion: reduce)",
).matches;
/** Verdadeiro enquanto a abertura toca: o disco fica na pose do logo. */
let booting = !reducedMotion;
const disk = mountDisk(byId("disk") as unknown as SVGSVGElement);
let scale = 1;

function fit(): void {
  scale = Math.min(window.innerWidth / STAGE_W, window.innerHeight / STAGE_H);
  const x = (window.innerWidth - STAGE_W * scale) / 2;
  const y = (window.innerHeight - STAGE_H * scale) / 2;
  stage.style.transform = `translate(${x}px, ${y}px) scale(${scale})`;
}
window.addEventListener("resize", fit);
fit();

// ---- barra superior
function buildTop(): void {
  const top = byId("top");
  const ns = "http://www.w3.org/2000/svg";
  const mark = document.createElementNS(ns, "svg");
  mark.setAttribute("width", "18");
  mark.setAttribute("height", "18");
  mark.setAttribute("viewBox", "0 0 64 64");
  for (const d of MARK_PATHS) {
    const p = document.createElementNS(ns, "path");
    p.setAttribute("d", d);
    p.setAttribute("fill", "#f3f3f3");
    mark.append(p);
  }
  mark.style.pointerEvents = "none";
  const win = getCurrentWindow();
  const controls = el("div", undefined, "controls");
  const icon = (inner: string): string =>
    `<svg width="12" height="12" aria-hidden="true">${inner}</svg>`;
  const make = (label: string, inner: string, fn: () => void) => {
    const b = el("button");
    b.type = "button";
    b.setAttribute("aria-label", label);
    b.innerHTML = icon(inner);
    b.onclick = fn;
    return b;
  };
  controls.append(
    make("Minimizar", '<path d="M1 6h10" stroke="#aaa"/>', () => {
      void win.minimize();
    }),
    make(
      "Maximizar",
      '<rect x="1.5" y="1.5" width="9" height="9" fill="none" stroke="#aaa"/>',
      () => {
        void win.toggleMaximize();
      },
    ),
    make("Fechar", '<path d="M1 1l10 10M11 1L1 11" stroke="#aaa"/>', () => {
      void win.close();
    }),
  );
  const name = el("span", "KLYN", "name");
  const grow = el("span", undefined, "grow");
  grow.setAttribute("data-tauri-drag-region", "");
  top.replaceChildren(mark, name, grow, controls);
}

// ---- derivados do modelo
function installedVersion(): string | null {
  return model.status?.installed ?? model.local?.installed ?? null;
}

function platformKey(): string {
  return model.status?.platform ?? model.local?.platform ?? "";
}

function currentNews(): NewsItem[] {
  return model.status?.news ?? model.local?.cache?.news ?? [];
}

function diskPhase(): DiskPhase {
  if (booting) return { kind: "intro" };
  switch (model.mode) {
    case "loading":
      return { kind: "loading" };
    case "offline":
      return { kind: "offline" };
    case "checking-files":
      return { kind: "busy" };
    case "working":
      if (model.stage === "download") {
        const f = model.total > 0 ? model.received / model.total : 0;
        return { kind: "down", fraction: f };
      }
      return { kind: "busy" };
    default: {
      const s = model.status;
      if (s && s.updateAvailable && s.platformNotice === null)
        return { kind: "update" };
      return { kind: "ready" };
    }
  }
}

function summaryFor(): { lead: string; text: string } {
  if (model.auto !== null)
    return {
      lead: `Abrindo o Klyn em ${model.auto} s.`,
      text: "O launcher fecha quando o Klyn abrir.",
    };
  if (model.notice) return model.notice;
  const s = model.status;
  const first = currentNews()[0];
  const lastNote = first ? ` ${first.title}.` : "";
  switch (model.mode) {
    case "loading":
      return { lead: "Consultando o feed.", text: "" };
    case "checking-files":
      return { lead: "Verificando arquivos.", text: "" };
    case "offline": {
      const when = model.local?.cache
        ? ` As notas ao lado são as da última consulta, em ${formatCheckedAt(model.local.cache.checkedAt)}.`
        : "";
      return installedVersion()
        ? {
            lead: "Sem conexão.",
            text: `O Klyn instalado abre normalmente. Novidades e atualizações precisam de internet.${when}`,
          }
        : {
            lead: "Sem conexão.",
            text: "Para instalar o Klyn, o launcher precisa de conexão com a internet.",
          };
    }
    case "working":
      return {
        lead: `Instalando a ${s?.latest ?? ""}`,
        text: installedVersion()
          ? ` sobre a ${installedVersion()}. Nada é alterado até a verificação passar.`
          : ". Nada é alterado até a verificação passar.",
      };
    default:
      break;
  }
  if (!s) return { lead: "", text: "" };
  const action = primaryAction(s);
  switch (action) {
    case "launcher-outdated":
      return {
        lead: "Este launcher está antigo.",
        text: "Instale um launcher novo para continuar atualizando o Klyn.",
      };
    case "no-build":
      return { lead: "Sem build.", text: s.platformNotice ?? "" };
    case "install":
      return {
        lead: `A ${s.latest} está pronta.`,
        text: `O Klyn ainda não está instalado.${lastNote}`,
      };
    case "update":
      return {
        lead: `A ${s.latest} está pronta.`,
        text: ` Você usa a ${s.installed}.${lastNote}`,
      };
    default:
      return { lead: "Tudo pronto.", text: lastNote.trim() };
  }
}

function labelFor(): string {
  const s = model.status;
  switch (model.mode) {
    case "loading":
      return "Verificando versões";
    case "offline":
      return "Sem conexão";
    case "checking-files":
      return "Verificando arquivos";
    case "working":
      return "Atualizando";
    default:
      break;
  }
  if (!s) return "";
  switch (primaryAction(s)) {
    case "update":
      return "Atualização disponível";
    case "install":
      return "Não instalado";
    case "launcher-outdated":
      return "Launcher antigo";
    case "no-build":
      return "Sem build";
    default:
      return "Instalada";
  }
}

function versionFor(): string {
  const s = model.status;
  if (model.mode === "working" && s) return s.latest;
  if (s && model.mode === "idle") {
    const a = primaryAction(s);
    return a === "update" || a === "install"
      ? s.latest
      : (s.installed ?? s.latest);
  }
  return installedVersion() ?? model.local?.cache?.latest ?? "Klyn";
}

// ---- construção da tela
const menu = byId("menu");

function closeMenu(): void {
  menu.classList.remove("open");
}

function openMenu(anchor: HTMLElement): void {
  const online = model.mode === "idle" && model.status !== null;
  const items: [string, string, boolean, () => void][] = [
    [
      "Configurações",
      "Atalhos, pasta, integridade e desinstalar",
      model.mode !== "working",
      () => settingsPanel.open(),
    ],
    [
      "Verificar atualizações",
      "Consulta o feed de novo",
      model.mode !== "working",
      () => void boot(),
    ],
    [
      model.status ? `Reinstalar a ${model.status.latest}` : "Reinstalar",
      "Baixa e instala o pacote outra vez",
      online && !!model.status && primaryAction(model.status) !== "no-build",
      () => void install(),
    ],
  ];
  menu.replaceChildren(
    ...items.map(([title, hint, enabled, fn]) => {
      const b = el("button");
      b.type = "button";
      b.disabled = !enabled;
      b.append(title, el("small", hint));
      b.onclick = () => {
        closeMenu();
        fn();
      };
      return b;
    }),
  );
  const a = anchor.getBoundingClientRect();
  const s = stage.getBoundingClientRect();
  menu.style.left = `${(a.left - s.left) / scale}px`;
  menu.style.top = `${(a.bottom - s.top) / scale + 8}px`;
  menu.classList.add("open");
}

interface ProgressRefs {
  percent: HTMLElement;
  fill: HTMLElement;
  step: HTMLElement;
  detail: HTMLElement;
}
let progressRefs: ProgressRefs | null = null;

function progressBlock(): HTMLElement {
  const percent = el("div", undefined, "percent");
  const fill = el("b");
  const bar = el("div", undefined, "bar");
  bar.append(fill);
  const step = el("div", undefined, "step");
  const detail = el("div", undefined, "detail");
  const cancel = button(
    "Cancelar",
    () => void invoke("cancel_install"),
    "cancel",
  );
  const block = el("div", undefined, "progress");
  block.append(percent, bar, step, detail, cancel);
  progressRefs = { percent, fill, step, detail };
  updateProgress();
  return block;
}

function updateProgress(): void {
  if (!progressRefs) return;
  const { percent, fill, step, detail } = progressRefs;
  const downloading = model.stage === "download";
  const fraction =
    downloading && model.total > 0 ? model.received / model.total : 1;
  const pct = Math.floor(fraction * 100);
  percent.textContent = "";
  percent.append(String(pct), el("small", "%"));
  fill.style.width = `${pct}%`;
  step.textContent = STAGE_TITLE[model.stage];
  if (downloading) {
    const speed = speedOf(model.samples);
    const parts = [
      model.total > 0
        ? `${mbNumber(model.received)} de ${formatMb(model.total)}`
        : "",
      speed > 0 ? `${mbNumber(speed)} MB/s` : "",
      formatEta(model.total - model.received, speed) ?? "",
    ].filter((p) => p !== "");
    detail.textContent = parts.join("  ·  ");
  } else if (model.stage === "verify") {
    detail.textContent = "Comparando com o hash publicado no feed";
  } else {
    detail.textContent = "A instalação anterior só é trocada no fim";
  }
}

function actionsBlock(): HTMLElement[] {
  const nodes: HTMLElement[] = [];
  const s = model.status;
  const installed = installedVersion();
  const links = el("div", undefined, "links");
  const idle = model.mode === "idle" || model.mode === "offline";

  let action: Action | null = null;
  if (model.mode === "idle" && s) action = primaryAction(s);
  else if (model.mode === "offline") action = installed ? "launch" : "install";

  if (model.mode === "working") return [progressBlock()];

  if (model.auto !== null) {
    const now = button("Abrir agora", () => void launch(), "primary");
    const stay = el("div", undefined, "links");
    stay.append(button("Ficar no launcher", () => cancelAuto()));
    return [now, stay];
  }

  if (action) {
    const label =
      s && model.mode === "idle"
        ? actionLabel(action, s)
        : action === "launch"
          ? "Iniciar Klyn"
          : "Instalar";
    const primary = button(label, () => void onPrimary(action), "primary");
    primary.disabled =
      action === "launcher-outdated" ||
      action === "no-build" ||
      (action === "install" && model.mode === "offline");
    nodes.push(primary);
  }

  if (idle && installed) {
    if (action === "update" || action === "launcher-outdated") {
      links.append(button(`Abrir a ${installed}`, () => void launch()));
    }
    links.append(
      button("Verificar arquivos", () => void checkFiles()),
      button("Abrir pasta", () => void openFolder()),
    );
  } else if (idle) {
    links.append(button("Abrir pasta", () => void openFolder()));
  }
  if (model.mode === "offline") {
    links.append(button("Tentar de novo", () => void boot()));
  }
  if (idle) {
    const more = button("•••", () => openMenu(more));
    more.setAttribute("aria-label", "Mais ações");
    links.append(more);
  }
  if (links.childElementCount > 0) nodes.push(links);
  return nodes;
}

function renderLeft(): void {
  closeMenu();
  progressRefs = null;
  const summary = summaryFor();
  const sum = el("div", undefined, "summary");
  sum.append(
    el("strong", summary.lead),
    summary.text ? ` ${summary.text.trim()}` : "",
  );
  const actions = el("div", undefined, "actions");
  actions.append(...actionsBlock());
  byId("left").replaceChildren(
    el("div", labelFor(), "label"),
    el("div", versionFor(), "version"),
    sum,
    actions,
  );
}

let notesKey = "";

function renderNotes(): void {
  const news = currentNews().slice(0, 3);
  const root = byId("notes");
  const key = `${news.map((n) => n.id + n.title).join("|")}|${model.status?.updateAvailable === true}|${model.mode === "loading"}|${model.mode === "offline"}`;
  if (key === notesKey) return;
  notesKey = key;
  const nodes: HTMLElement[] = [el("div", "O que mudou", "label heading")];
  if (model.mode === "offline") {
    const when = model.local?.cache
      ? `Notas da última consulta, em ${formatCheckedAt(model.local.cache.checkedAt)}.`
      : "As novidades dependem de conexão.";
    nodes.push(el("p", when, "caption"));
  }
  if (news.length === 0) {
    nodes.push(
      el(
        "p",
        model.mode === "loading"
          ? "Buscando as notas..."
          : "Ainda não há notas para mostrar.",
        "empty",
      ),
    );
  }
  const highlightFirst = model.status?.updateAvailable === true;
  news.forEach((n, i) => {
    const entry = el(
      "div",
      undefined,
      `entry${i === 1 ? " older" : i === 2 ? " oldest" : ""}`,
    );
    const meta = el("div", undefined, "meta");
    if (i === 0 && highlightFirst) meta.append(el("i"));
    meta.append(el("b", formatDate(n.date)));
    entry.append(meta, el("h3", n.title));
    if (n.body) entry.append(el("p", n.body));
    nodes.push(entry);
  });
  root.replaceChildren(...nodes);
}

function renderFoot(): void {
  const s = model.status;
  const span = (label: string, strong: string): HTMLElement => {
    const node = el("span", label);
    node.append(el("b", strong));
    return node;
  };
  const plat = platformName(platformKey());
  const nodes: HTMLElement[] = [];
  if (plat) {
    const chip = button(plat, () => void openFolder(), "chip");
    const dir = model.local?.installDir;
    chip.dataset.tip = `${plat} (${platformKey()})${dir ? `\nPasta: ${dir}` : ""}\nClique para abrir a pasta`;
    chip.setAttribute("aria-label", `${plat}. Abrir a pasta de instalação`);
    nodes.push(chip);
  }
  nodes.push(el("span", "Estável"));
  if (s?.packageBytes) nodes.push(el("span", formatMb(s.packageBytes)));
  nodes.push(el("span", undefined, "grow"));
  nodes.push(span("Instalada ", installedVersion() ?? "nenhuma"));
  const available =
    s?.latest ??
    model.local?.cache?.latest ??
    (model.mode === "loading" ? "..." : "sem consulta");
  nodes.push(span("Disponível ", available));
  byId("foot").replaceChildren(...nodes);
}

function setLights(): void {
  const halo = byId("halo");
  const beam = byId("beam");
  const phase = diskPhase().kind;
  halo.style.opacity =
    phase === "offline" ? "0.25" : phase === "ready" ? "1" : "0.8";
  beam.style.opacity =
    phase === "offline" ? "0" : phase === "ready" ? "0.55" : "0.85";
  beam.style.transform =
    phase === "update" ? "rotate(-9deg) translateX(40px)" : "none";
}

function renderNet(): void {
  const net = byId("net");
  const off = model.mode === "offline";
  net.classList.toggle("on", off);
  net.textContent = off
    ? "Offline. O launcher não consegue buscar nem baixar atualizações agora."
    : "";
}

function render(): void {
  renderNet();
  renderLeft();
  renderNotes();
  renderFoot();
  disk.set(diskPhase());
  setLights();
}

// ---- ações
async function launch(): Promise<void> {
  try {
    await invoke("launch_app");
    await getCurrentWindow().close();
  } catch (e) {
    clearAuto();
    model.notice = {
      lead: "Não foi possível abrir.",
      text: toCmdError(e).message,
    };
    render();
  }
}

async function openFolder(): Promise<void> {
  try {
    await invoke("open_install_dir");
  } catch (e) {
    model.notice = {
      lead: "Não foi possível abrir a pasta.",
      text: toCmdError(e).message,
    };
    render();
  }
}

async function checkFiles(): Promise<void> {
  model.mode = "checking-files";
  model.notice = null;
  render();
  const started = Date.now();
  try {
    const r = await invoke<{ result: string }>("verify_files");
    await sleep(Math.max(0, STAGE_MIN_MS - (Date.now() - started)));
    model.notice = {
      lead: "Verificação concluída.",
      text: verificationText(r.result),
    };
  } catch (e) {
    model.notice = {
      lead: "Não foi possível verificar.",
      text: toCmdError(e).message,
    };
  }
  model.mode = model.status ? "idle" : "offline";
  render();
}

async function onPrimary(action: Action): Promise<void> {
  if (action === "launch") await launch();
  else if (action === "install" || action === "update") await install();
}

const sleep = (ms: number): Promise<void> =>
  new Promise((resolve) => setTimeout(resolve, ms));

async function install(): Promise<void> {
  model.mode = "working";
  model.notice = null;
  model.stage = "download";
  model.received = 0;
  model.total = 0;
  model.samples = [];
  render();

  // As etapas chegam do Rust quando acontecem; a tela segura cada uma por um tempo mínimo.
  let shown: Stage = "download";
  let shownAt = Date.now();
  const queue: Stage[] = [];
  let drain = false;
  const showNext = async (): Promise<void> => {
    if (drain) return;
    drain = true;
    while (queue.length > 0) {
      const wait = STAGE_MIN_MS - (Date.now() - shownAt);
      if (wait > 0) await sleep(wait);
      shown = queue.shift() ?? shown;
      shownAt = Date.now();
      model.stage = shown;
      disk.set(diskPhase());
      updateProgress();
    }
    drain = false;
  };

  const channel = new Channel<{
    stage: Stage;
    received: number;
    total: number;
  }>();
  channel.onmessage = (p) => {
    if (p.stage === "download") {
      model.received = p.received;
      model.total = p.total;
      model.samples.push({ t: performance.now(), bytes: p.received });
      if (model.samples.length > 30) model.samples.shift();
      if (shown === "download" && queue.length === 0) {
        disk.set(diskPhase());
        updateProgress();
      }
    } else if (queue[queue.length - 1] !== p.stage && shown !== p.stage) {
      queue.push(p.stage);
      void showNext();
    }
  };

  try {
    await invoke("install_latest", { onProgress: channel });
    while (queue.length > 0 || drain) await sleep(50);
    await sleep(Math.max(0, STAGE_MIN_MS - (Date.now() - shownAt)));
    await boot();
    model.notice = {
      lead: "Pronto.",
      text: `O Klyn ${installedVersion() ?? ""} está instalado.`,
    };
    render();
  } catch (e) {
    const err = toCmdError(e);
    await refreshAfterFailure();
    model.notice = {
      lead:
        err.kind === "cancelled" ? "Cancelado." : "Não foi possível concluir.",
      text: failureText(err),
    };
    render();
  }
}

async function refreshAfterFailure(): Promise<void> {
  model.mode = "idle";
  model.local = await invoke<LocalStatus>("local_status").catch(
    () => model.local,
  );
  try {
    model.status = await invoke<UpdateStatus>("check_update");
  } catch {
    model.status = null;
    model.mode = "offline";
  }
}

async function boot(): Promise<void> {
  model.mode = "loading";
  model.notice = null;
  model.status = null;
  render();
  model.local = await invoke<LocalStatus>("local_status").catch(() => null);
  const saved = await invoke<{ openBehavior: OpenBehavior }>(
    "get_settings",
  ).catch(() => null);
  model.openBehavior = saved?.openBehavior ?? "stay";
  try {
    model.status = await invoke<UpdateStatus>("check_update");
    model.mode = "idle";
  } catch (e) {
    model.status = null;
    model.mode = "offline";
    const err = toCmdError(e);
    // Erro de feed inválido não é falta de conexão: mostra o motivo.
    if (err.kind !== "network") {
      model.notice = {
        lead: "Não foi possível consultar o feed.",
        text: err.message,
      };
    }
  }
  render();
  startAutoIfWanted();
}

// ---- abrir o Klyn sozinho (preferência do usuário)
let autoTimer = 0;
/** A contagem acontece no máximo uma vez por abertura do launcher. */
let autoUsed = false;

function clearAuto(): void {
  window.clearInterval(autoTimer);
  model.auto = null;
}

function cancelAuto(): void {
  clearAuto();
  render();
}

function startAutoIfWanted(): void {
  if (autoUsed || booting || model.auto !== null) return;
  if (model.openBehavior !== "open-klyn" || model.mode !== "idle") return;
  const s = model.status;
  if (!s || primaryAction(s) !== "launch") return;
  autoUsed = true;
  model.auto = 3;
  render();
  autoTimer = window.setInterval(() => {
    if (model.auto === null) return;
    model.auto -= 1;
    if (model.auto <= 0) {
      window.clearInterval(autoTimer);
      void launch();
      return;
    }
    // Só o texto da contagem muda, para a animação de entrada não repetir a cada segundo.
    const lead = document.querySelector(".summary strong");
    if (lead) lead.textContent = `Abrindo o Klyn em ${model.auto} s.`;
  }, 1000);
}

// ---- configurações
const settingsPanel = mountSettings(byId("settings"), {
  installed: () => installedVersion(),
  installDir: () => model.local?.installDir ?? "",
  platform: () => platformName(platformKey()),
  behavior: () => model.openBehavior,
  setBehavior: async (b) => {
    const r = await invoke<{ openBehavior: OpenBehavior }>(
      "set_open_behavior",
      {
        behavior: b,
      },
    );
    model.openBehavior = r.openBehavior;
  },
  openFolder: async () => {
    await invoke("open_install_dir");
  },
  createShortcuts: async () => {
    await invoke("create_shortcuts");
    return "";
  },
  verify: async () => {
    const r = await invoke<{ result: string }>("verify_files");
    return verificationText(r.result);
  },
  uninstall: async () => {
    await invoke("uninstall_klyn");
    settingsPanel.close();
    await boot();
    model.notice = {
      lead: "Klyn desinstalado.",
      text: "Os arquivos e os atalhos deste usuário foram removidos.",
    };
    render();
  },
  onClose: () => render(),
});

// ---- a luz e o disco acompanham o mouse de leve
if (!reducedMotion) {
  let tx = 0;
  let ty = 0;
  let cx = 0;
  let cy = 0;
  window.addEventListener("pointermove", (e) => {
    tx = (e.clientX / window.innerWidth) * 2 - 1;
    ty = (e.clientY / window.innerHeight) * 2 - 1;
  });
  document.addEventListener("pointerleave", () => {
    tx = 0;
    ty = 0;
  });
  const follow = (): void => {
    cx += (tx - cx) * 0.07;
    cy += (ty - cy) * 0.07;
    if (Math.abs(tx - cx) > 0.0005 || Math.abs(ty - cy) > 0.0005) {
      stage.style.setProperty("--mx", cx.toFixed(3));
      stage.style.setProperty("--my", cy.toFixed(3));
    }
    requestAnimationFrame(follow);
  };
  follow();
}

document.addEventListener("click", (e) => {
  if (!(e.target as HTMLElement).closest(".menu, .links button")) closeMenu();
});

buildTop();
render();
disk.snap();
const booted = boot();

if (reducedMotion) {
  byId("intro").remove();
  stage.classList.remove("booting");
} else {
  const cover = byId("intro");
  const reveal = (): void => {
    booting = false;
    stage.classList.remove("booting");
    disk.set(diskPhase());
    startAutoIfWanted();
  };
  const intro: Intro = playIntro(cover, reveal, booted);
  const skip = (): void => intro.skip();
  cover.addEventListener("pointerdown", skip);
  const onKey = (): void => skip();
  document.addEventListener("keydown", onKey);
  void intro.done.then(() => document.removeEventListener("keydown", onKey));
}

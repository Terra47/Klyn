import { invoke, Channel } from "@tauri-apps/api/core";
import "./styles.css";
import { LABELS, primaryAction, type UpdateStatus } from "./state";

const root = document.getElementById("app");

function render(content: HTMLElement[]): void {
  root?.replaceChildren(...content);
}

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  text?: string,
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  return node;
}

async function showStatus(): Promise<void> {
  render([el("h1", "Klyn"), el("p", "Verificando versões...")]);
  let status: UpdateStatus;
  try {
    status = await invoke<UpdateStatus>("check_update");
  } catch (e) {
    const retry = el("button", "Tentar de novo");
    retry.onclick = () => void showStatus();
    render([el("h1", "Sem conexão com o feed"), el("p", String(e)), retry]);
    return;
  }
  const action = primaryAction(status);
  const button = el("button", LABELS[action]);
  button.disabled = action === "launcher-outdated" || action === "no-build";
  button.onclick = () => void run(action, button);
  const nodes: HTMLElement[] = [
    el("h1", "Klyn"),
    el(
      "p",
      `Instalada: ${status.installed ?? "-"}. Disponível: ${status.latest}.`,
    ),
    button,
  ];
  if (status.platformNotice) nodes.push(el("p", status.platformNotice));
  if (status.news.length > 0) {
    const list = el("ul");
    for (const item of status.news)
      list.append(el("li", `${item.date}: ${item.title}`));
    nodes.push(list);
  }
  render(nodes);
}

async function run(action: string, button: HTMLButtonElement): Promise<void> {
  button.disabled = true;
  try {
    if (action === "launch") {
      await invoke("launch_app");
      return;
    }
    const bar = el("progress");
    bar.max = 1;
    bar.value = 0;
    root?.append(bar);
    const channel = new Channel<{ received: number; total: number }>();
    channel.onmessage = (p) => {
      bar.value = p.total > 0 ? p.received / p.total : 0;
    };
    await invoke("install_latest", { onProgress: channel });
    await showStatus();
  } catch (e) {
    render([
      el("h1", "Não foi possível concluir"),
      el("p", String(e)),
      el("p", ""),
    ]);
    const retry = el("button", "Voltar");
    retry.onclick = () => void showStatus();
    root?.append(retry);
  }
}

void showStatus();

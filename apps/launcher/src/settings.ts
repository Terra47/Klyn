/** Painel de configurações do launcher: ocupa a coluna da esquerda e usa o mesmo estilo da tela. */

export type OpenBehavior = "stay" | "open-klyn";

export interface SettingsCtx {
  installed: () => string | null;
  installDir: () => string;
  /** "Windows x64", "Linux x64" ou o que o sistema informar. */
  platform: () => string;
  behavior: () => OpenBehavior;
  setBehavior: (b: OpenBehavior) => Promise<void>;
  openFolder: () => Promise<void>;
  createShortcuts: () => Promise<string>;
  verify: () => Promise<string>;
  uninstall: () => Promise<void>;
  onClose: () => void;
}

export interface SettingsPanel {
  open: () => void;
  close: () => void;
  isOpen: () => boolean;
  refresh: () => void;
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

export function mountSettings(
  root: HTMLElement,
  ctx: SettingsCtx,
): SettingsPanel {
  let opened = false;
  let confirming = false;
  const messages = new Map<string, string>();
  const busy = new Set<string>();

  const link = (
    label: string,
    onClick: () => void,
    disabled = false,
  ): HTMLButtonElement => {
    const b = el("button", label, "set-link");
    b.type = "button";
    b.disabled = disabled;
    b.onclick = onClick;
    return b;
  };

  /** Roda uma ação assíncrona com o botão travado e guarda a mensagem do resultado. */
  const run = (key: string, task: () => Promise<string | void>): void => {
    busy.add(key);
    messages.delete(key);
    refresh();
    void task()
      .then((msg) => {
        if (msg) messages.set(key, msg);
      })
      .catch((e: unknown) => {
        const text =
          typeof e === "object" && e !== null && "message" in e
            ? String((e as { message: unknown }).message)
            : String(e);
        messages.set(key, text);
      })
      .finally(() => {
        busy.delete(key);
        refresh();
      });
  };

  const row = (
    key: string,
    title: string,
    hint: string,
    actions: HTMLElement[],
  ): HTMLElement => {
    const r = el("div", undefined, "set-row");
    r.append(el("h3", title), el("p", hint, "hint"));
    if (actions.length > 0) {
      const a = el("div", undefined, "set-actions");
      a.append(...actions);
      r.append(a);
    }
    const msg = messages.get(key);
    if (msg) r.append(el("p", msg, "msg"));
    return r;
  };

  function refresh(): void {
    const installed = ctx.installed() !== null;
    const head = el("div", undefined, "set-head");
    head.append(
      el("div", "Configurações", "label"),
      link("Voltar", () => close()),
    );

    const shortcutsHint = ctx.platform().startsWith("Linux")
      ? "Cria a entrada do Klyn no menu de aplicativos deste usuário."
      : "Cria os atalhos do Klyn na Área de Trabalho e no Menu Iniciar deste usuário.";
    const rows: HTMLElement[] = [
      row("shortcuts", "Atalhos", shortcutsHint, [
        link(
          busy.has("shortcuts") ? "Criando..." : "Criar atalhos",
          () =>
            run("shortcuts", async () => {
              await ctx.createShortcuts();
              return "Atalhos criados.";
            }),
          !installed || busy.has("shortcuts"),
        ),
      ]),
      row(
        "folder",
        "Pasta do Klyn",
        ctx.installDir() || "Pasta de dados do usuário",
        [
          link("Abrir pasta", () =>
            run("folder", async () => {
              await ctx.openFolder();
            }),
          ),
        ],
      ),
      row(
        "verify",
        "Integridade",
        "Confere o executável instalado com o SHA-256 gravado na instalação.",
        [
          link(
            busy.has("verify") ? "Verificando..." : "Verificar arquivos",
            () => run("verify", () => ctx.verify()),
            !installed || busy.has("verify"),
          ),
        ],
      ),
    ];

    const behavior = el("div", undefined, "set-segment");
    const options: [OpenBehavior, string][] = [
      ["stay", "Ficar no launcher"],
      ["open-klyn", "Abrir o Klyn se estiver atualizado"],
    ];
    for (const [value, label] of options) {
      const b = el("button", label, ctx.behavior() === value ? "on" : "");
      b.type = "button";
      b.setAttribute("aria-pressed", String(ctx.behavior() === value));
      b.onclick = () => {
        void ctx.setBehavior(value).then(refresh);
      };
      behavior.append(b);
    }
    const behaviorRow = el("div", undefined, "set-row");
    behaviorRow.append(
      el("h3", "Ao abrir o launcher"),
      el(
        "p",
        "Com a segunda opção, o Klyn abre sozinho depois de 3 segundos e dá para cancelar.",
        "hint",
      ),
      behavior,
    );
    rows.push(behaviorRow);

    const dangerActions = confirming
      ? [
          link(
            busy.has("uninstall") ? "Removendo..." : "Sim, desinstalar",
            () => {
              run("uninstall", async () => {
                await ctx.uninstall();
                confirming = false;
              });
            },
            busy.has("uninstall"),
          ),
          link("Cancelar", () => {
            confirming = false;
            refresh();
          }),
        ]
      : [
          link(
            "Desinstalar o Klyn",
            () => {
              confirming = true;
              refresh();
            },
            !installed,
          ),
        ];
    rows.push(
      row(
        "uninstall",
        "Desinstalar",
        confirming
          ? "Isso remove o Klyn, os atalhos e os arquivos do launcher deste usuário. Não dá para desfazer. Dados que o Klyn guarda fora da pasta do launcher continuam no computador."
          : "Remove o Klyn, os atalhos e os arquivos do launcher deste usuário.",
        dangerActions,
      ),
    );
    root.replaceChildren(head, ...rows);
  }

  function open(): void {
    opened = true;
    confirming = false;
    messages.clear();
    refresh();
    root.classList.add("open");
    root.closest("#stage")?.classList.add("in-settings");
  }

  function close(): void {
    opened = false;
    root.classList.remove("open");
    root.closest("#stage")?.classList.remove("in-settings");
    ctx.onClose();
  }

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && opened) close();
  });

  return { open, close, isOpen: () => opened, refresh };
}

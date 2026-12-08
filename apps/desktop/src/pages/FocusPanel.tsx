import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type FocusConfigDto } from "../bindings";
import { Button } from "../components/ui/Button";
import { Switch } from "../components/ui/Switch";
import { TextField } from "../components/ui/TextField";
import { useToast } from "../components/ui/Toast";

function ListEditor({
  label,
  help,
  items,
  onChange,
}: {
  label: string;
  help: string;
  items: string[];
  onChange: (items: string[]) => void;
}) {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const add = () => {
    const n = text.trim().toLowerCase();
    if (n && !items.includes(n)) onChange([...items, n]);
    setText("");
  };
  return (
    <div className="flex max-w-md flex-col gap-2 text-sm">
      <span className="text-muted">{label}</span>
      <p className="text-xs text-muted">{help}</p>
      <ul className="flex flex-wrap gap-2">
        {items.map((n) => (
          <li
            key={n}
            className="flex items-center gap-2 rounded-md border border-border px-2 py-1 text-xs"
          >
            <span className="selectable">{n}</span>
            <button
              type="button"
              className="text-muted hover:text-text"
              aria-label={t("focus.settings.remove", { name: n })}
              onClick={() => onChange(items.filter((x) => x !== n))}
            >
              ×
            </button>
          </li>
        ))}
      </ul>
      <div className="flex items-end gap-2">
        <div className="flex-1">
          <TextField
            label={t("focus.settings.addLabel")}
            value={text}
            placeholder="programa.exe"
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") add();
            }}
          />
        </div>
        <Button variant="secondary" onClick={add}>
          {t("focus.settings.add")}
        </Button>
      </div>
    </div>
  );
}

/** Ajustes do Modo Foco (Configurações): modo automático, plano de energia e as duas listas. */
export function FocusPanel() {
  const { t } = useTranslation();
  const toast = useToast();
  const [cfg, setCfg] = useState<FocusConfigDto | null>(null);
  const [supported, setSupported] = useState(true);

  useEffect(() => {
    void commands.focusGet().then((r) => {
      if (r.status === "ok") {
        setCfg(r.data.config);
        setSupported(r.data.supported);
      }
    });
  }, []);

  async function save(next: FocusConfigDto) {
    setCfg(next);
    const r = await commands.focusSetConfig(next);
    if (r.status === "ok") setCfg(r.data.config);
    else toast("failure", r.error);
  }

  if (!cfg || !supported) return null;
  return (
    <section className="flex max-w-md flex-col gap-4 text-sm">
      <h2 className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("focus.settings.title")}
      </h2>
      <p className="text-xs text-muted">{t("focus.settings.intro")}</p>
      <div>
        <Switch
          label={t("focus.settings.auto")}
          checked={cfg.auto}
          onCheckedChange={(v) => void save({ ...cfg, auto: v })}
        />
        <p className="ml-8 mt-1 text-xs text-muted">{t("focus.settings.autoHelp")}</p>
      </div>
      <div>
        <Switch
          label={t("focus.settings.plan")}
          checked={cfg.powerPlan}
          onCheckedChange={(v) => void save({ ...cfg, powerPlan: v })}
        />
        <p className="ml-8 mt-1 text-xs text-muted">{t("focus.settings.planHelp")}</p>
      </div>
      <ListEditor
        label={t("focus.settings.focusApps")}
        help={t("focus.settings.focusAppsHelp")}
        items={cfg.focusApps}
        onChange={(focusApps) => void save({ ...cfg, focusApps })}
      />
      <ListEditor
        label={t("focus.settings.secondary")}
        help={t("focus.settings.secondaryHelp")}
        items={cfg.secondaryApps}
        onChange={(secondaryApps) => void save({ ...cfg, secondaryApps })}
      />
      <p className="text-xs text-muted">{t("focus.settings.never")}</p>
    </section>
  );
}

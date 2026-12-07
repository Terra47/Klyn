import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { Button } from "../components/ui/Button";
import { setLanguage, type Language } from "../i18n";
import { savedTheme, setTheme } from "../lib/theme";
import { buildBackup, parseBackup } from "./settingsBackup";

/** Backup local das preferências em um arquivo. Nada vai para a internet. */
export function BackupPanel() {
  const { t, i18n } = useTranslation();
  const input = useRef<HTMLInputElement>(null);
  const [msg, setMsg] = useState<string | null>(null);

  const exportFile = async () => {
    const [ret, dest] = await Promise.all([
      commands.getQuarantineRetention(),
      commands.getCleanupDestination(),
    ]);
    const backup = buildBackup({
      theme: savedTheme(),
      language: i18n.language as Language,
      quarantineRetention: ret.status === "ok" ? ret.data : "7d",
      cleanupDestination: dest.status === "ok" ? dest.data : "quarantine",
    });
    const url = URL.createObjectURL(
      new Blob([JSON.stringify(backup, null, 2)], { type: "application/json" }),
    );
    const a = document.createElement("a");
    a.href = url;
    a.download = "klyn-preferencias.json";
    a.click();
    URL.revokeObjectURL(url);
    setMsg(t("backup.saved"));
  };

  const importFile = async (file: File | undefined) => {
    if (!file) return;
    const parsed = file.size > 4096 ? null : parseBackup(await file.text());
    if (!parsed) {
      setMsg(t("backup.invalid"));
      return;
    }
    const r1 = await commands.setQuarantineRetention(parsed.quarantineRetention);
    const r2 = await commands.setCleanupDestination(parsed.cleanupDestination);
    setTheme(parsed.theme);
    setLanguage(parsed.language);
    setMsg(r1.status === "ok" && r2.status === "ok" ? t("backup.restored") : t("backup.partial"));
  };

  return (
    <section className="flex max-w-md flex-col gap-2 text-sm">
      <span className="text-muted">{t("backup.title")}</span>
      <p className="text-xs text-muted">{t("backup.help")}</p>
      <div className="flex gap-2">
        <Button variant="secondary" onClick={() => void exportFile()}>
          {t("backup.export")}
        </Button>
        <Button variant="secondary" onClick={() => input.current?.click()}>
          {t("backup.import")}
        </Button>
        <input
          ref={input}
          type="file"
          accept="application/json,.json"
          className="hidden"
          onChange={(e) => {
            void importFile(e.target.files?.[0]);
            e.target.value = "";
          }}
        />
      </div>
      {msg && (
        <p role="status" className="text-xs text-muted">
          {msg}
        </p>
      )}
    </section>
  );
}

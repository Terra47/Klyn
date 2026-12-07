import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { Select } from "../components/ui/Select";
import { BackupPanel } from "./BackupPanel";
import { LanguageSelect } from "../components/LanguageSelect";
import { ThemeToggle } from "../components/ThemeToggle";

const RETENTION_CODES = ["7d", "30d", "3m"] as const;

function QuarantineSelect() {
  const { t } = useTranslation();
  const [value, setValue] = useState<string>("7d");
  const [error, setError] = useState(false);

  useEffect(() => {
    void commands.getQuarantineRetention().then((r) => {
      if (r.status === "ok") setValue(r.data);
    });
  }, []);

  const change = async (code: string) => {
    const previous = value;
    setValue(code);
    const r = await commands.setQuarantineRetention(code);
    if (r.status === "error") {
      setValue(previous);
      setError(true);
    } else {
      setError(false);
    }
  };

  return (
    <div className="flex max-w-xs flex-col gap-2">
      <Select
        label={t("settings.quarantine")}
        value={value}
        onValueChange={(v) => void change(v)}
        options={RETENTION_CODES.map((c) => ({ value: c, label: t(`settings.retention.${c}`) }))}
      />
      <p className="text-xs text-muted">{t("settings.quarantineHelp")}</p>
      {error && (
        <p role="alert" className="text-xs">
          {t("settings.quarantineError")}
        </p>
      )}
    </div>
  );
}

const DESTINATION_CODES = ["quarantine", "recycle", "permanent"] as const;

function DestinationSelect() {
  const { t } = useTranslation();
  const [value, setValue] = useState<string>("quarantine");
  const [error, setError] = useState(false);

  useEffect(() => {
    void commands.getCleanupDestination().then((r) => {
      if (r.status === "ok") setValue(r.data);
    });
  }, []);

  const change = async (code: string) => {
    const previous = value;
    setValue(code);
    const r = await commands.setCleanupDestination(code);
    if (r.status === "error") {
      setValue(previous);
      setError(true);
    } else {
      setError(false);
    }
  };

  return (
    <div className="flex max-w-xs flex-col gap-2">
      <Select
        label={t("settings.destination")}
        value={value}
        onValueChange={(v) => void change(v)}
        options={DESTINATION_CODES.map((c) => ({
          value: c,
          label: t(`settings.destinations.${c}`),
        }))}
      />
      <p className="text-xs text-muted">{t("settings.destinationHelp")}</p>
      {error && (
        <p role="alert" className="text-xs">
          {t("settings.destinationError")}
        </p>
      )}
    </div>
  );
}

export function SettingsPage() {
  const { t } = useTranslation();
  return (
    <section className="flex flex-col gap-6">
      <h1 className="text-2xl font-semibold tracking-tight">{t("settings.title")}</h1>

      <div className="max-w-xs">
        <LanguageSelect />
      </div>

      <div className="flex max-w-xs flex-col gap-2 text-sm">
        <span className="text-muted">{t("settings.theme")}</span>
        <ThemeToggle iconOnly={false} />
      </div>

      <DestinationSelect />
      <QuarantineSelect />
      <BackupPanel />

      <div className="flex flex-col gap-1 text-sm">
        <Link to="/componentes" className="w-fit text-text underline underline-offset-4">
          {t("gallery.open")}
        </Link>
        <span className="text-muted">{t("gallery.openHelp")}</span>
      </div>
    </section>
  );
}

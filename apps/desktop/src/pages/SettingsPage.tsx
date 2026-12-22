import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "../bindings";
import { PageTitle } from "../components/ui/Page";
import { Switch } from "../components/ui/Switch";
import { Select } from "../components/ui/Select";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { alertsEnabled, setAlertsEnabled } from "../lib/alerts";
import { INTRO_MODES, savedIntroMode, setIntroMode, type IntroMode } from "../lib/introSetting";
import { BackupPanel } from "./BackupPanel";
import { LanguageSelect } from "../components/LanguageSelect";
import { ThemeToggle } from "../components/ThemeToggle";
import { isLinux } from "../lib/platform";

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

function IntroSetting() {
  const { t } = useTranslation();
  const [mode, setMode] = useState<IntroMode>(() => savedIntroMode());
  return (
    <div className="flex max-w-md flex-col gap-2 text-sm">
      <span className="text-muted">{t("settings.intro")}</span>
      <SegmentedControl
        label={t("settings.intro")}
        options={INTRO_MODES.map((m) => ({ value: m, label: t(`settings.introModes.${m}`) }))}
        value={mode}
        onValueChange={(m) => {
          setMode(m);
          setIntroMode(m);
        }}
      />
      <span className="text-muted">{t("settings.introHelp")}</span>
    </div>
  );
}

function AlertsSetting() {
  const { t } = useTranslation();
  const [on, setOn] = useState(() => alertsEnabled());
  return (
    <div className="flex max-w-md flex-col gap-2 text-sm">
      <span className="text-muted">{t("settings.alerts")}</span>
      <Switch
        label={t("settings.alertsSwitch")}
        checked={on}
        onCheckedChange={(v) => {
          setOn(v);
          setAlertsEnabled(v);
        }}
      />
      <span className="text-muted">{t("settings.alertsHelp")}</span>
    </div>
  );
}

function BackgroundSetting() {
  const { t } = useTranslation();
  const [on, setOn] = useState(true);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    void commands.getCloseToTray().then(
      (v) => {
        setOn(v);
        setReady(true);
      },
      () => {},
    );
  }, []);

  if (!ready) return null;
  return (
    <div className="flex max-w-md flex-col gap-2 text-sm">
      <span className="text-muted">{t("settings.background")}</span>
      <Switch
        label={t("settings.backgroundSwitch")}
        checked={on}
        onCheckedChange={(v) => {
          setOn(v);
          void commands.setCloseToTray(v);
        }}
      />
      <span className="text-muted">{t("settings.backgroundHelp")}</span>
    </div>
  );
}

function AdminSetting() {
  const { t } = useTranslation();
  const [mode, setMode] = useState<"normal" | "admin">("normal");
  const [error, setError] = useState(false);

  useEffect(() => {
    void commands.getRunAsAdmin().then((r) => {
      if (r.status === "ok") setMode(r.data ? "admin" : "normal");
    });
  }, []);

  const change = async (next: "normal" | "admin") => {
    const previous = mode;
    setMode(next);
    setError(false);
    const r = await commands.setRunAsAdmin(next === "admin");
    if (r.status === "error") {
      setMode(previous);
      setError(true);
    }
  };

  return (
    <div className="flex max-w-md flex-col gap-2 text-sm">
      <span className="text-muted">{t("settings.admin")}</span>
      <SegmentedControl
        label={t("settings.admin")}
        options={[
          { value: "normal", label: t("settings.adminModes.normal") },
          { value: "admin", label: t("settings.adminModes.admin") },
        ]}
        value={mode}
        onValueChange={(m) => void change(m)}
      />
      <span className="text-muted">{t("settings.adminHelp")}</span>
      {error && (
        <p role="alert" className="text-text">
          {t("settings.adminError")}
        </p>
      )}
    </div>
  );
}

import { BgAlertsPanel } from "./BgAlertsPanel";
import { FocusPanel } from "./FocusPanel";
import { OverlayPanel } from "./OverlayPanel";

export function SettingsPage() {
  const { t } = useTranslation();
  return (
    <section className="flex flex-col gap-10">
      <PageTitle title={t("settings.title")} />

      <div className="max-w-xs">
        <LanguageSelect />
      </div>

      <div className="flex max-w-xs flex-col gap-2 text-sm">
        <span className="text-muted">{t("settings.theme")}</span>
        <ThemeToggle iconOnly={false} />
      </div>

      <IntroSetting />

      <AlertsSetting />

      <BackgroundSetting />

      {!isLinux() && <AdminSetting />}

      <FocusPanel />

      <BgAlertsPanel />

      <OverlayPanel />

      <DestinationSelect />
      <QuarantineSelect />
      <BackupPanel />

      <p className="text-sm text-muted">{t("settings.version", { version: __APP_VERSION__ })}</p>

      <div className="flex flex-col gap-1 text-sm">
        <Link to="/componentes" className="w-fit text-text underline underline-offset-4">
          {t("gallery.open")}
        </Link>
        <span className="text-muted">{t("gallery.openHelp")}</span>
      </div>
    </section>
  );
}

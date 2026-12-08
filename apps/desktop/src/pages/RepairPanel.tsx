import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../components/ui/Button";

// Ordem recomendada: DISM repara a imagem que o SFC usa como fonte; depois o SFC confere os arquivos.
const COMMANDS = ["DISM /Online /Cleanup-Image /RestoreHealth", "sfc /scannow"] as const;
const SEQUENCE = COMMANDS.join("\n");

/**
 * SFC e DISM são ferramentas do próprio Windows que pedem administrador e demoram.
 * O Klyn não as executa sozinho: mostra o passo a passo e deixa copiar o comando.
 */
export function RepairPanel() {
  const { t } = useTranslation();
  const [copied, setCopied] = useState<string | null>(null);

  const copy = async (cmd: string) => {
    try {
      await navigator.clipboard.writeText(cmd);
      setCopied(cmd);
    } catch {
      setCopied(null);
    }
  };

  const copySequence = async () => {
    try {
      await navigator.clipboard.writeText(SEQUENCE);
      setCopied("sequence");
    } catch {
      setCopied(null);
    }
  };

  return (
    <section aria-labelledby="reparo" className="border-t border-border pt-6">
      <h2 id="reparo" className="text-xs font-medium uppercase tracking-widest text-muted">
        {t("repair.title")}
      </h2>
      <p className="mt-2 text-xs text-muted">{t("repair.intro")}</p>
      <ol className="mt-3 list-decimal pl-5 text-sm">
        <li>{t("repair.step1")}</li>
        <li>{t("repair.step2")}</li>
        <li>{t("repair.step3")}</li>
      </ol>
      <ul className="mt-3 flex flex-col gap-2">
        {COMMANDS.map((c) => (
          <li key={c} className="flex flex-wrap items-center justify-between gap-2">
            <code className="rounded border border-border px-2 py-1 text-xs">{c}</code>
            <Button variant="secondary" onClick={() => void copy(c)}>
              {copied === c ? t("repair.copied") : t("repair.copy")}
            </Button>
          </li>
        ))}
      </ul>
      <div className="mt-3">
        <Button variant="secondary" onClick={() => void copySequence()}>
          {copied === "sequence" ? t("repair.copied") : t("repair.copySequence")}
        </Button>
        <p className="mt-1 text-xs text-muted">{t("repair.sequenceNote")}</p>
      </div>
      <p className="mt-4 text-xs text-muted">{t("repair.footnote")}</p>
    </section>
  );
}

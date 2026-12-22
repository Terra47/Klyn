/** Estado do launcher, devolvido por `check_update` no lado Rust. */
export interface NewsItem {
  id: string;
  title: string;
  /** Formato AAAA-MM-DD. */
  date: string;
  body: string;
}

export interface UpdateStatus {
  installed: string | null;
  latest: string;
  updateAvailable: boolean;
  launcherSupported: boolean;
  platform: string;
  platformNotice: string | null;
  packageBytes: number | null;
  news: NewsItem[];
}

/** Dados locais de `local_status`: valem mesmo sem rede. */
export interface LocalStatus {
  installed: string | null;
  platform: string;
  installDir: string;
  cache: { latest: string; checkedAt: number; news: NewsItem[] } | null;
}

export type ErrorKind = "hash" | "network" | "cancelled" | "in-use" | "other";
export interface CmdError {
  kind: ErrorKind;
  message: string;
}

export type Stage = "download" | "verify" | "extract";

export type Action =
  "install" | "update" | "launch" | "launcher-outdated" | "no-build";

/** Escolhe a ação principal a mostrar. O launcher desatualizado vence qualquer outra. */
export function primaryAction(s: UpdateStatus): Action {
  if (!s.launcherSupported) return "launcher-outdated";
  if (s.installed === null) return s.platformNotice ? "no-build" : "install";
  return s.updateAvailable ? "update" : "launch";
}

/** Texto do botão principal. */
export function actionLabel(action: Action, s: UpdateStatus): string {
  switch (action) {
    case "install":
      return `Instalar ${s.latest}`;
    case "update":
      return `Atualizar para ${s.latest}`;
    case "launch":
      return "Iniciar Klyn";
    case "launcher-outdated":
      return "Atualize o launcher";
    case "no-build":
      return "Sem build para este sistema";
  }
}

/** Nome da plataforma como aparece no rodapé. */
export function platformName(key: string): string {
  switch (key) {
    case "windows-x86_64":
      return "Windows x64";
    case "linux-x86_64":
      return "Linux x64";
    default:
      return key;
  }
}

const MONTHS = [
  "janeiro",
  "fevereiro",
  "março",
  "abril",
  "maio",
  "junho",
  "julho",
  "agosto",
  "setembro",
  "outubro",
  "novembro",
  "dezembro",
];

/** "2026-12-09" vira "9 de dezembro". Se o formato for outro, devolve o texto como veio. */
export function formatDate(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!m) return iso;
  const month = MONTHS[Number(m[2]) - 1];
  return month ? `${Number(m[3])} de ${month}` : iso;
}

/** Data de uma consulta guardada, dada em segundos desde 1970 (fuso local). */
export function formatCheckedAt(seconds: number): string {
  const d = new Date(seconds * 1000);
  return `${d.getDate()} de ${MONTHS[d.getMonth()] ?? ""}`;
}

/** Bytes em MB com vírgula decimal: 65400000 vira "62,4 MB". */
export function formatMb(bytes: number): string {
  return `${(bytes / 1048576).toFixed(1).replace(".", ",")} MB`;
}

/** Só o número em MB, para "39,3 de 62,4 MB". */
export function mbNumber(bytes: number): string {
  return (bytes / 1048576).toFixed(1).replace(".", ",");
}

/** Tempo restante em palavras curtas. Devolve `null` enquanto a velocidade é desconhecida. */
export function formatEta(
  remainingBytes: number,
  bytesPerSecond: number,
): string | null {
  if (bytesPerSecond <= 0) return null;
  const s = Math.ceil(remainingBytes / bytesPerSecond);
  if (s < 60) return `faltam ${s} s`;
  const min = Math.floor(s / 60);
  return `faltam ${min} min ${s % 60} s`;
}

/** Velocidade média por janela deslizante de amostras (tempo em ms, bytes acumulados). */
export function speedOf(samples: { t: number; bytes: number }[]): number {
  const first = samples[0];
  const last = samples[samples.length - 1];
  if (!first || !last || last.t <= first.t) return 0;
  return ((last.bytes - first.bytes) * 1000) / (last.t - first.t);
}

export const STAGE_TITLE: Record<Stage, string> = {
  download: "Baixando pacote...",
  verify: "Verificando integridade SHA-256...",
  extract: "Extraindo e instalando...",
};

/** Mensagem curta para uma falha, no tom do launcher. */
export function failureText(e: CmdError): string {
  switch (e.kind) {
    case "hash":
      return "A verificação SHA-256 falhou. O pacote foi descartado e nada foi alterado.";
    case "network":
      return "Não foi possível falar com o servidor. Confira a conexão e tente de novo.";
    case "cancelled":
      return "Instalação cancelada. Nada foi alterado.";
    case "in-use":
      return "O Klyn está aberto, talvez escondido na bandeja do Windows. Feche-o (ícone da bandeja, Sair) e tente de novo. Nada foi alterado.";
    default:
      return e.message;
  }
}

/** Texto de "Verificar arquivos", conforme o resultado de `verify_files`. */
export function verificationText(result: string): string {
  switch (result) {
    case "intact":
      return "Arquivos conferidos. O executável bate com o registro da instalação.";
    case "present-no-record":
      return "O executável está na pasta. Esta instalação é antiga e não guardou o SHA-256 para comparar.";
    case "changed":
      return "O executável mudou desde a instalação. Use Reinstalar para restaurar.";
    default:
      return "Falta o executável na pasta de instalação. Use Reinstalar para restaurar.";
  }
}

/** Interpreta o erro de um comando Tauri, que chega como objeto ou como texto. */
export function toCmdError(e: unknown): CmdError {
  if (typeof e === "object" && e !== null && "kind" in e && "message" in e) {
    return e as CmdError;
  }
  return { kind: "other", message: String(e) };
}

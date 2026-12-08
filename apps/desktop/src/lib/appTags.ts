export type AppTag = "driver" | "system" | "xbox";

/**
 * Selo de cuidado ao desinstalar. É uma pista pelo nome, não uma garantia: serve para a pessoa
 * parar e pensar antes de remover algo que pode afetar jogos, drivers ou outros programas.
 */
export function appTag(a: { name: string }): AppTag | null {
  const n = a.name;
  if (/\bxbox\b/i.test(n)) return "xbox";
  if (/chipset|\bdrivers?\b|firmware|geforce|radeon|realtek|nvidia|bluetooth|touchpad/i.test(n))
    return "driver";
  if (/redistributable|\.net\b|webview2|\bruntime\b|windows software development kit/i.test(n))
    return "system";
  return null;
}

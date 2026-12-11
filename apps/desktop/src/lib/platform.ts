/** Sistema em que a interface roda, deduzido do navegador embutido (sem chamada ao backend). */
export function isLinux(userAgent: string = navigator.userAgent): boolean {
  return /Linux|X11/i.test(userAgent) && !/Android|Windows/i.test(userAgent);
}

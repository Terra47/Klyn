import { afterEach } from "vitest";

// Alguns testes rodam em ambiente node (sem DOM); o preparo do DOM só vale nos demais.
if (typeof document !== "undefined") {
  await import("@testing-library/jest-dom/vitest");
  const { cleanup } = await import("@testing-library/react");
  const { default: i18n } = await import("../i18n");

  // Testes rodam em pt-BR, independente do idioma do ambiente.
  await i18n.changeLanguage("pt-BR");
  afterEach(() => cleanup());

  // jsdom não implementa estes recursos usados pelo Radix.
  class ResizeObserverStub {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  globalThis.ResizeObserver ??= ResizeObserverStub;
  Element.prototype.scrollIntoView ??= () => {};
  Element.prototype.hasPointerCapture ??= () => false;
}

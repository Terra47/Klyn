import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { RouterProvider } from "@tanstack/react-router";
import "./i18n";
import { router } from "./router";
import { OverlayView } from "./components/OverlayView";
import { applyTheme, savedTheme } from "./lib/theme";
import "./styles.css";

applyTheme(savedTheme());

// Sem o menu do navegador (Recarregar, Inspecionar...): só onde há texto para copiar.
document.addEventListener("contextmenu", (e) => {
  const el = e.target instanceof Element ? e.target : null;
  if (
    !el?.closest(
      "input, textarea, [contenteditable='true'], .selectable, pre, code, [role='alert']",
    )
  )
    e.preventDefault();
});

const root = document.getElementById("root");
if (!root) throw new Error("elemento #root não encontrado");

// A janela do overlay carrega a mesma página com `#/overlay`; só mostra as medidas.
const isOverlay = window.location.hash.startsWith("#/overlay");

createRoot(root).render(
  <StrictMode>{isOverlay ? <OverlayView /> : <RouterProvider router={router} />}</StrictMode>,
);

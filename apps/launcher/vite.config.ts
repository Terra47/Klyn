import { defineConfig } from "vitest/config";

// Porta fixa exigida pelo Tauri em desenvolvimento (devUrl em tauri.conf.json).
export default defineConfig({
  clearScreen: false,
  server: { port: 1421, strictPort: true },
  test: { environment: "node" },
});

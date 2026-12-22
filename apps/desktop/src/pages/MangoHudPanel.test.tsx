import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import "../i18n";

const status = vi.fn();
const preview = vi.fn();
const save = vi.fn();
vi.mock("../bindings", () => ({
  commands: {
    mangohudStatus: () => status(),
    mangohudPreview: (o: unknown) => preview(o),
    mangohudSave: (o: unknown) => save(o),
  },
}));

import { MangoHudPanel } from "./MangoHudPanel";

const base = {
  binary: null,
  layerInstalled: false,
  flatpakExtension: false,
  configPath: "/home/a/.config/MangoHud/MangoHud.conf",
  configExists: false,
  configIsKlyn: false,
};

describe("MangoHudPanel", () => {
  beforeEach(() => {
    status.mockReset();
    preview.mockReset().mockResolvedValue({ status: "ok", data: "fps\n" });
    save.mockReset();
  });

  it("não mostra nada antes de verificar", () => {
    render(<MangoHudPanel />);
    expect(screen.queryByText(/MangoHud\.conf/)).toBeNull();
    expect(status).not.toHaveBeenCalled();
  });

  it("avisa quando o MangoHud não existe e não oferece instalação automática", async () => {
    status.mockResolvedValue({ status: "ok", data: base });
    render(<MangoHudPanel />);
    await userEvent.click(screen.getByRole("button", { name: /verificar|check/i }));
    await waitFor(() => expect(screen.getByText(/não foi encontrado|was not found/i)).toBeTruthy());
    expect(screen.queryByRole("button", { name: /instalar|install/i })).toBeNull();
  });

  it("salva e mostra o backup quando o arquivo anterior era de outra origem", async () => {
    status.mockResolvedValue({ status: "ok", data: { ...base, binary: "/usr/bin/mangohud" } });
    save.mockResolvedValue({
      status: "ok",
      data: { path: "/p/MangoHud.conf", backup: "/p/MangoHud.conf.klyn-backup" },
    });
    render(<MangoHudPanel />);
    await userEvent.click(screen.getByRole("button", { name: /verificar|check/i }));
    await userEvent.click(await screen.findByRole("button", { name: /salvar|save/i }));
    await waitFor(() => expect(screen.getByRole("status").textContent).toContain("klyn-backup"));
    expect(save).toHaveBeenCalledOnce();
  });
});

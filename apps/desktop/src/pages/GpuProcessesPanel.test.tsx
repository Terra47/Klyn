import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import "../i18n";

const gpuProcesses = vi.fn();
vi.mock("../bindings", () => ({ commands: { gpuProcesses: () => gpuProcesses() } }));

import { GpuProcessesPanel } from "./GpuProcessesPanel";

describe("GpuProcessesPanel", () => {
  beforeEach(() => gpuProcesses.mockReset());

  it("mostra a leitura e usa hífen onde o dado não existe", async () => {
    gpuProcesses.mockResolvedValue({
      status: "ok",
      data: {
        processes: [
          { pid: 7, name: "jogo", utilizationPercent: 42.4, vramBytes: 1073741824 },
          { pid: 9, name: "video", utilizationPercent: null, vramBytes: null },
        ],
        measuring: false,
        denied: 0,
      },
    });
    render(<GpuProcessesPanel />);
    await waitFor(() => expect(screen.getByText(/jogo/)).toBeTruthy());
    expect(screen.getByText(/^42[.,]4%$/)).toBeTruthy();
    expect(screen.getAllByText("-").length).toBe(2);
  });

  it("explica quando a leitura falha", async () => {
    gpuProcesses.mockResolvedValue({ status: "error", error: "sem permissão" });
    render(<GpuProcessesPanel />);
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("sem permissão"));
  });
});

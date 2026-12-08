import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const temperatures = vi.fn();
vi.mock("../bindings", () => ({ commands: { temperatures: () => temperatures() } }));

import { refreshMs, TemperatureProvider, useTemperature } from "./temperature";

function Probe({ id }: { id: string }) {
  const { temp } = useTemperature();
  return <p data-testid={id}>{temp?.cpu?.celsius ?? "sem leitura"}</p>;
}

const reading = (source: string) => ({ celsius: 61, source });

describe("temperatura compartilhada", () => {
  beforeEach(() => {
    temperatures.mockReset();
    temperatures.mockResolvedValue({
      status: "ok",
      data: { cpu: reading("msiAfterburner"), gpu: reading("nvml") },
    });
  });

  it("duas telas leem a mesma varredura e mostram o mesmo valor", async () => {
    render(
      <TemperatureProvider>
        <Probe id="painel" />
        <Probe id="desempenho" />
      </TemperatureProvider>,
    );
    await waitFor(() => expect(screen.getByTestId("painel").textContent).toBe("61"));
    expect(screen.getByTestId("desempenho").textContent).toBe("61");
    expect(temperatures).toHaveBeenCalledTimes(1);
  });

  it("não varre sem nenhuma tela usando", async () => {
    render(<TemperatureProvider>{null}</TemperatureProvider>);
    await new Promise((r) => setTimeout(r, 30));
    expect(temperatures).not.toHaveBeenCalled();
  });

  it("fontes rápidas atualizam a cada 2 s, WMI a cada 5 s", () => {
    const t = (cpu: string, gpu: string) => ({ cpu: reading(cpu), gpu: reading(gpu) }) as never;
    expect(refreshMs(t("hwinfo", "nvml"))).toBe(2000);
    expect(refreshMs(t("libreHardwareMonitor", "nvml"))).toBe(5000);
  });
});

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ProcessDto_Deserialize as Process } from "../bindings";
import "../i18n";
import { MemoryProcessTable } from "./MemoryProcessTable";
import { ToastProvider } from "./ui/Toast";

vi.mock("../bindings", () => ({ commands: {} }));

const MIB = 1024 * 1024;
const mk = (over: Partial<Process>): Process =>
  ({
    pid: 1,
    name: "a.exe",
    path: "C:\\Apps\\a.exe",
    privateBytes: 10 * MIB,
    workingSetBytes: 20 * MIB,
    partlyDenied: false,
    protected: false,
    frozen: false,
    efficiency: false,
    ...over,
  }) as Process;

function show(procs: Process[]) {
  render(
    <ToastProvider>
      <MemoryProcessTable
        procs={procs}
        locale="pt-BR"
        focusConfig={undefined}
        onFocusConfig={() => undefined}
        onEnd={() => undefined}
        onChanged={() => undefined}
      />
    </ToastProvider>,
  );
}

describe("tabela de consumo por processo", () => {
  const procs = [
    mk({ pid: 10, name: "claude.exe", privateBytes: 300 * MIB }),
    mk({ pid: 11, name: "claude.exe", privateBytes: 100 * MIB }),
    mk({
      pid: 12,
      name: "claude.exe",
      privateBytes: 200 * MIB,
      growthBytesPerMinute: 8 * MIB,
      growthObservedMinutes: 10,
    }),
    mk({ pid: 20, name: "solo.exe", growthCollectingMinutes: 4, growthDeltaBytes: 8 * MIB }),
  ];

  it("agrupa pelo executável e o vazamento de um filho aparece na linha do app", async () => {
    show(procs);
    expect(screen.getByText(/claude\.exe \(3\)/)).toBeTruthy();
    expect(screen.queryByText("(10)")).toBeNull();
    expect(screen.getByText(/Vazamento provável/)).toBeTruthy();
    // Ao expandir, os PIDs individuais aparecem e o que vaza fica marcado.
    await userEvent.click(screen.getByRole("button", { name: /claude\.exe/ }));
    expect(screen.getByText("(12)")).toBeTruthy();
    expect(screen.getAllByText(/Vazamento provável/)).toHaveLength(2);
  });

  it("mostra a coleta em andamento em vez de um traço vazio", () => {
    show(procs);
    expect(screen.getByText(/coletando \(4/)).toBeTruthy();
  });
});

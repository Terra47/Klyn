import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { DataTable, type Column } from "./DataTable";

type Row = { id: string; n: number };
const rows: Row[] = Array.from({ length: 1000 }, (_, i) => ({ id: String(i), n: (i * 7) % 1000 }));
const columns: Column<Row>[] = [
  { id: "n", header: "Número", cell: (r) => String(r.n), sortValue: (r) => r.n, align: "right" },
  { id: "id", header: "Id", cell: (r) => r.id },
];

describe("DataTable", () => {
  it("desenha só as linhas visíveis (virtualização)", () => {
    render(
      <DataTable columns={columns} rows={rows} rowKey={(r) => r.id} caption="T" height={180} />,
    );
    const body = screen.getAllByRole("row").length;
    expect(body).toBeLessThan(40);
    expect(screen.getByRole("table")).toHaveAttribute("aria-rowcount", "1001");
  });

  it("ordena ao clicar e expõe aria-sort", async () => {
    render(
      <DataTable columns={columns} rows={rows} rowKey={(r) => r.id} caption="T" height={180} />,
    );
    const header = screen.getByRole("columnheader", { name: "Número" });
    await userEvent.click(within(header).getByRole("button"));
    expect(header).toHaveAttribute("aria-sort", "ascending");
    const firstCell = screen.getAllByRole("row")[1];
    expect(firstCell).toHaveTextContent(/^0/);
    await userEvent.click(within(header).getByRole("button"));
    expect(header).toHaveAttribute("aria-sort", "descending");
    expect(screen.getAllByRole("row")[1]).toHaveTextContent(/^999/);
    await userEvent.click(within(header).getByRole("button"));
    expect(header).not.toHaveAttribute("aria-sort");
  });

  it("coluna sem sortValue não vira botão", () => {
    render(
      <DataTable columns={columns} rows={rows} rowKey={(r) => r.id} caption="T" height={180} />,
    );
    expect(
      within(screen.getByRole("columnheader", { name: "Id" })).queryByRole("button"),
    ).toBeNull();
  });
});

vi.mock("uplot", () => {
  const instances: { setData: ReturnType<typeof vi.fn>; destroy: ReturnType<typeof vi.fn> }[] = [];
  class UPlotMock {
    setData = vi.fn();
    destroy = vi.fn();
    setSize = vi.fn();
    constructor() {
      instances.push(this);
    }
    static instances = instances;
  }
  return { default: UPlotMock };
});

describe("LineChart", () => {
  it("tem rótulo acessível, mostra o último valor ao leitor de tela e envia dados ao uPlot", async () => {
    const { LineChart } = await import("./LineChart");
    const uplot = (await import("uplot")).default as unknown as {
      instances: { setData: ReturnType<typeof vi.fn> }[];
    };
    const { rerender, unmount } = render(
      <LineChart label="CPU" times={[1, 2]} values={[10, 20]} unit="%" yRange={[0, 100]} />,
    );
    expect(screen.getByRole("img", { name: "CPU" })).toBeInTheDocument();
    expect(screen.getByText("CPU: 20%")).toBeInTheDocument();
    rerender(
      <LineChart
        label="CPU"
        times={[1, 2, 3]}
        values={[10, 20, null]}
        unit="%"
        yRange={[0, 100]}
      />,
    );
    expect(screen.getByText("CPU: —")).toBeInTheDocument();
    expect(uplot.instances[0]?.setData).toHaveBeenLastCalledWith([
      [1, 2, 3],
      [10, 20, null],
    ]);
    unmount();
  });
});

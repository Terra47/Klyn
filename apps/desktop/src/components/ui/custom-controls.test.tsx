import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import { SegmentedControl } from "./SegmentedControl";
import { Select } from "./Select";

const options = [
  { value: "a", label: "Alfa" },
  { value: "b", label: "Beta" },
  { value: "c", label: "Charlie" },
];

function SelectHarness() {
  const [value, setValue] = useState("a");
  return <Select label="Letra" options={options} value={value} onValueChange={setValue} />;
}

describe("Select próprio", () => {
  it("abre, navega por teclado, escolhe com Enter e fecha com Esc", async () => {
    render(<SelectHarness />);
    const box = screen.getByRole("combobox", { name: "Letra" });
    expect(box).toHaveTextContent("Alfa");
    expect(screen.queryByRole("listbox")).toBeNull();

    box.focus();
    await userEvent.keyboard("{ArrowDown}");
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    expect(box).toHaveAttribute("aria-expanded", "true");

    await userEvent.keyboard("{ArrowDown}{Enter}");
    expect(box).toHaveTextContent("Beta");
    expect(screen.queryByRole("listbox")).toBeNull();

    await userEvent.keyboard("{ArrowDown}{Escape}");
    expect(screen.queryByRole("listbox")).toBeNull();
    expect(box).toHaveTextContent("Beta");
  });

  it("escolhe com o mouse e marca a opção atual", async () => {
    render(<SelectHarness />);
    await userEvent.click(screen.getByRole("combobox"));
    expect(screen.getByRole("option", { name: "Alfa" })).toHaveAttribute("aria-selected", "true");
    await userEvent.click(screen.getByRole("option", { name: "Charlie" }));
    expect(screen.getByRole("combobox")).toHaveTextContent("Charlie");
  });

  it("busca por digitação e fecha ao clicar fora", async () => {
    render(
      <>
        <SelectHarness />
        <button>fora</button>
      </>,
    );
    screen.getByRole("combobox").focus();
    await userEvent.keyboard("c{Enter}");
    expect(screen.getByRole("combobox")).toHaveTextContent("Charlie");
    await userEvent.click(screen.getByRole("combobox"));
    expect(screen.getByRole("listbox")).toBeInTheDocument();
    await userEvent.click(screen.getByText("fora"));
    expect(screen.queryByRole("listbox")).toBeNull();
  });
});

function SegHarness() {
  const [v, setV] = useState("a");
  return <SegmentedControl label="Modo" options={options} value={v} onValueChange={setV} />;
}

describe("SegmentedControl próprio", () => {
  it("troca com clique e com setas, mantendo um único item na ordem de Tab", async () => {
    render(<SegHarness />);
    const group = screen.getByRole("radiogroup", { name: "Modo" });
    expect(group).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Alfa" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Beta" })).toHaveAttribute("tabindex", "-1");

    await userEvent.click(screen.getByRole("radio", { name: "Beta" }));
    expect(screen.getByRole("radio", { name: "Beta" })).toBeChecked();

    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "Charlie" })).toBeChecked();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "Alfa" })).toBeChecked();
  });
});

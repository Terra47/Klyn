import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { Button } from "./Button";
import { Checkbox } from "./Checkbox";
import { ConfirmDialog } from "./ConfirmDialog";
import { MetricIndicator } from "./MetricIndicator";
import { PlanPreview } from "./PlanPreview";
import { Switch } from "./Switch";
import { TextField } from "./TextField";
import { ToastProvider, useToast } from "./Toast";
import { ErrorState, UnavailableState } from "./states";

describe("Button", () => {
  it("dispara onClick e respeita disabled", async () => {
    const onClick = vi.fn();
    const { rerender } = render(<Button onClick={onClick}>Salvar</Button>);
    await userEvent.click(screen.getByRole("button", { name: "Salvar" }));
    expect(onClick).toHaveBeenCalledTimes(1);
    rerender(
      <Button onClick={onClick} disabled>
        Salvar
      </Button>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Salvar" }));
    expect(onClick).toHaveBeenCalledTimes(1);
  });
});

describe("TextField", () => {
  it("liga rótulo e erro ao campo", () => {
    render(<TextField label="Nome" error="Obrigatório" />);
    const input = screen.getByLabelText("Nome");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(input).toHaveAccessibleDescription("Obrigatório");
  });
});

describe("Switch e Checkbox", () => {
  function Harness() {
    const [on, setOn] = useState(false);
    const [checked, setChecked] = useState(false);
    return (
      <>
        <Switch label="Ativar" checked={on} onCheckedChange={setOn} />
        <Checkbox label="Aceito" checked={checked} onCheckedChange={setChecked} />
      </>
    );
  }
  it("alternam pelo teclado e pelo rótulo", async () => {
    render(<Harness />);
    const sw = screen.getByRole("switch", { name: "Ativar" });
    await userEvent.click(screen.getByText("Ativar"));
    expect(sw).toBeChecked();
    const cb = screen.getByRole("checkbox", { name: "Aceito" });
    cb.focus();
    await userEvent.keyboard(" ");
    expect(cb).toBeChecked();
  });
});

describe("ConfirmDialog", () => {
  it("só confirma quando o usuário clica em confirmar", async () => {
    const onConfirm = vi.fn();
    function Harness() {
      const [open, setOpen] = useState(true);
      return (
        <ConfirmDialog
          open={open}
          onOpenChange={setOpen}
          title="Remover?"
          description="Não dá para desfazer."
          confirmLabel="Remover"
          cancelLabel="Cancelar"
          onConfirm={onConfirm}
          danger
        />
      );
    }
    render(<Harness />);
    expect(screen.getByRole("dialog", { name: "Remover?" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it("chama onConfirm ao confirmar", async () => {
    const onConfirm = vi.fn();
    render(
      <ConfirmDialog
        open
        onOpenChange={() => {}}
        title="Remover?"
        description="x"
        confirmLabel="Remover"
        cancelLabel="Cancelar"
        onConfirm={onConfirm}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Remover" }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });
});

describe("MetricIndicator", () => {
  const base = {
    label: "CPU",
    unit: "%",
    window: "média de 1,0 s",
    source: "PDH",
    sourceLabel: "Fonte",
    unavailableText: "Indisponível",
    locale: "pt-BR",
  };
  it("mostra valor, unidade, janela e fonte", () => {
    render(<MetricIndicator {...base} value={12.34} />);
    expect(screen.getByText("12,3")).toBeInTheDocument();
    expect(screen.getByText(/média de 1,0 s · Fonte: PDH/)).toBeInTheDocument();
  });
  it("não inventa número quando indisponível", () => {
    render(<MetricIndicator {...base} value={null} unavailableReason="sem contador" />);
    expect(screen.getByText("Indisponível")).toBeInTheDocument();
    expect(screen.queryByText(/\d,\d/)).not.toBeInTheDocument();
    expect(screen.getByText(/sem contador/)).toBeInTheDocument();
  });
});

describe("PlanPreview", () => {
  const base = {
    title: "Limpar temporários",
    confirmLabel: "Aplicar",
    cancelLabel: "Cancelar",
    emptyText: "Nada a fazer.",
    onConfirm: () => {},
    onCancel: () => {},
  };
  it("lista os itens e habilita a confirmação", () => {
    render(
      <PlanPreview {...base} items={[{ id: "1", label: "C:\\Temp\\a.tmp", detail: "1 MB" }]} />,
    );
    expect(screen.getByText("C:\\Temp\\a.tmp")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Aplicar" })).toBeEnabled();
  });
  it("bloqueia a confirmação sem itens", () => {
    render(<PlanPreview {...base} items={[]} />);
    expect(screen.getByText("Nada a fazer.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Aplicar" })).toBeDisabled();
  });
});

describe("Toast", () => {
  function Trigger() {
    const toast = useToast();
    return (
      <>
        <button onClick={() => toast("failure", "Falhou")}>falha</button>
        <button onClick={() => toast("partial", "Parcial")}>parcial</button>
      </>
    );
  }
  it("falha usa role alert, parcial usa status, e fecha manualmente", async () => {
    render(
      <ToastProvider>
        <Trigger />
      </ToastProvider>,
    );
    await userEvent.click(screen.getByText("falha"));
    expect(screen.getByRole("alert")).toHaveTextContent("Falhou");
    await userEvent.click(screen.getByText("parcial"));
    expect(screen.getByRole("status")).toHaveTextContent("Parcial");
    const [close] = screen.getAllByRole("button", { name: "Fechar" });
    if (!close) throw new Error("botão Fechar não encontrado");
    await userEvent.click(close);
    expect(screen.queryByText("Falhou")).not.toBeInTheDocument();
  });
});

describe("estados", () => {
  it("erro anuncia como alerta; indisponível explica o motivo", () => {
    render(
      <>
        <ErrorState title="Falhou" />
        <UnavailableState title="GPU" reason="Sem contador neste PC" />
      </>,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("Falhou");
    expect(screen.getByText("Sem contador neste PC")).toBeInTheDocument();
  });
});

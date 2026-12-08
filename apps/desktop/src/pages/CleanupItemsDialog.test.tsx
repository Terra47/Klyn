import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { CleanupItemsDialog } from "./CleanupItemsDialog";

const items = [
  { path: "C:\\T\\a.tmp", name: "a.tmp", isDir: false, bytes: 10 },
  { path: "C:\\T\\b.tmp", name: "b.tmp", isDir: false, bytes: 20 },
];

function Harness({ onReview }: { onReview: (d: "quarantine" | "permanent") => void }) {
  const [selected, setSelected] = useState<Set<string>>(new Set());
  return (
    <CleanupItemsDialog
      open
      onClose={() => {}}
      name="Temporários"
      items={items as never}
      selected={selected}
      setSelected={setSelected}
      needsElevation={false}
      permanentSetting={false}
      onReview={onReview}
    />
  );
}

describe("CleanupItemsDialog", () => {
  it("só habilita as ações depois de selecionar e entrega o destino escolhido", () => {
    const onReview = vi.fn();
    render(<Harness onReview={onReview} />);
    const buttons = screen
      .getAllByRole("button")
      .filter((b) => /quarentena|de vez|quarantine|for good/i.test(b.textContent ?? ""));
    expect(buttons).toHaveLength(2);
    expect(buttons.every((b) => (b as HTMLButtonElement).disabled)).toBe(true);
    fireEvent.click(screen.getAllByRole("checkbox").at(0) as HTMLElement);
    expect(buttons.every((b) => !(b as HTMLButtonElement).disabled)).toBe(true);
    fireEvent.click(buttons.at(0) as HTMLElement);
    fireEvent.click(buttons.at(1) as HTMLElement);
    expect(onReview.mock.calls).toEqual([["quarantine"], ["permanent"]]);
  });
});

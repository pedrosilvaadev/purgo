import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useLanguageStore } from "../i18n";
import { GB } from "../test/utils";
import { SelectionFooter } from "./SelectionFooter";

beforeEach(() => {
  useLanguageStore.getState().setPreference("en");
});

describe("SelectionFooter", () => {
  it("shows the selected size, item count and destination", () => {
    render(
      <SelectionFooter bytes={1.5 * GB} count={3} destination="permanent" onClean={vi.fn()} />,
    );
    const summary = screen.getByText(/Selected:/).closest("p");
    expect(summary).toHaveTextContent("Selected: 1.5 GB (3 items) · Destination: Permanent");
  });

  it("names the Recycle Bin destination and translates to pt-BR", () => {
    useLanguageStore.getState().setPreference("pt-BR");
    render(<SelectionFooter bytes={GB / 2} count={1} destination="recycleBin" onClean={vi.fn()} />);
    const summary = screen.getByText(/Selecionado:/).closest("p");
    expect(summary).toHaveTextContent("Selecionado: 512 MB (1 item) · Destino: Lixeira");
  });

  it("disables the action when nothing is selected or a cleanup is running", async () => {
    const onClean = vi.fn();
    const { rerender } = render(
      <SelectionFooter bytes={0} count={0} destination="permanent" onClean={onClean} />,
    );
    expect(screen.getByRole("button", { name: "Clean" })).toBeDisabled();

    rerender(
      <SelectionFooter bytes={GB} count={1} destination="permanent" onClean={onClean} busy />,
    );
    expect(screen.getByRole("button", { name: "Clean" })).toBeDisabled();

    rerender(<SelectionFooter bytes={GB} count={1} destination="permanent" onClean={onClean} />);
    await userEvent.click(screen.getByRole("button", { name: "Clean" }));
    expect(onClean).toHaveBeenCalledTimes(1);
  });
});

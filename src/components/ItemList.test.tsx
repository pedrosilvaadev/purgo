import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { ItemList, type ListItem } from "./ItemList";

function item(id: string, name: string, bytes: number, sortValue?: number): ListItem {
  return { id, name, bytes, sortValue, detail: String(sortValue), checked: false };
}

const items = [item("a", "Zeta", 100, 3), item("b", "Área", 300, 1), item("c", "abc", 200, 2)];

function names() {
  return within(screen.getByRole("list"))
    .getAllByRole("listitem")
    .map((row) => within(row).getAllByRole("checkbox")[0]?.getAttribute("aria-label"));
}

function renderList(list: readonly ListItem[] = items, detailLabel: string | undefined = "Access") {
  render(<ItemList items={list} label="Files" detailLabel={detailLabel} onToggle={() => {}} />);
}

const sortBtn = (column: string) =>
  screen.getByRole("button", { name: new RegExp(`^(Sort by ${column}|${column}, sorted)`) });

describe("ItemList sorting", () => {
  it("sorts by size descending by default and toggles", async () => {
    renderList();
    expect(names()).toEqual(["Área", "abc", "Zeta"]);
    expect(sortBtn("Size")).toHaveAccessibleName("Size, sorted descending");
    expect(sortBtn("Name")).toHaveAccessibleName("Sort by Name");

    await userEvent.click(sortBtn("Size"));
    expect(names()).toEqual(["Zeta", "abc", "Área"]);
    expect(sortBtn("Size")).toHaveAccessibleName("Size, sorted ascending");
  });

  it("sorts by name ignoring accents and case", async () => {
    renderList();
    await userEvent.click(sortBtn("Name"));
    expect(names()).toEqual(["abc", "Área", "Zeta"]);
    expect(sortBtn("Name")).toHaveAccessibleName("Name, sorted ascending");

    await userEvent.click(sortBtn("Name"));
    expect(names()).toEqual(["Zeta", "Área", "abc"]);
    expect(sortBtn("Name")).toHaveAccessibleName("Name, sorted descending");
  });

  it("sorts by the detail column when every item has a sortValue", async () => {
    renderList();
    await userEvent.click(sortBtn("Access"));
    expect(names()).toEqual(["Zeta", "abc", "Área"]);
    await userEvent.click(sortBtn("Access"));
    expect(names()).toEqual(["Área", "abc", "Zeta"]);
  });

  it("does not offer detail sorting without sortValue", () => {
    renderList([item("a", "Zeta", 1), item("b", "abc", 2)]);
    expect(screen.queryByRole("button", { name: "Sort by Access" })).not.toBeInTheDocument();
  });
});

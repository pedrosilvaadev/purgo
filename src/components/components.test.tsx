import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Button, Checkbox, EmptyState, SizeBadge, Tooltip } from ".";

describe("Checkbox", () => {
  it("reports changes and supports the mixed state", async () => {
    const onChange = vi.fn();
    const { rerender } = render(
      <Checkbox checked={false} onCheckedChange={onChange} label="Cache" />,
    );
    await userEvent.click(screen.getByLabelText("Cache"));
    expect(onChange).toHaveBeenCalledWith(true);

    rerender(<Checkbox checked={false} indeterminate onCheckedChange={onChange} label="Cache" />);
    expect(screen.getByLabelText<HTMLInputElement>("Cache").indeterminate).toBe(true);
  });
});

describe("Tooltip", () => {
  it("shows on keyboard focus, describes the trigger and hides on Escape", async () => {
    render(
      <Tooltip label="Needs administrator rights">
        <button type="button">info</button>
      </Tooltip>,
    );
    const trigger = screen.getByRole("button", { name: "info" });
    await userEvent.tab();
    expect(trigger).toHaveFocus();
    expect(screen.getByRole("tooltip")).toHaveTextContent("Needs administrator rights");
    expect(trigger).toHaveAccessibleDescription("Needs administrator rights");

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });
});

describe("SizeBadge", () => {
  it("formats bytes for the locale", () => {
    render(<SizeBadge bytes={1_610_612_736} locale="pt-BR" />);
    expect(screen.getByText("1,5 GB")).toBeInTheDocument();
  });
});

describe("Button and EmptyState", () => {
  it("defaults to type=button so it never submits forms", () => {
    render(<Button>Go</Button>);
    expect(screen.getByRole("button", { name: "Go" })).toHaveAttribute("type", "button");
  });

  it("renders title, description and action", () => {
    render(
      <EmptyState title="Nothing here" description="All clean" action={<Button>Retry</Button>} />,
    );
    expect(screen.getByText("Nothing here")).toBeInTheDocument();
    expect(screen.getByText("All clean")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Retry" })).toBeInTheDocument();
  });
});

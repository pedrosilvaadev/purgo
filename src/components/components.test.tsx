import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { act } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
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

function stubRects(trigger: Partial<DOMRect>, bubble: { width: number; height: number }) {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (
    this: HTMLElement,
  ) {
    if (this.getAttribute("role") === "tooltip") return { ...bubble } as DOMRect;
    return { width: 0, height: 0, ...trigger } as DOMRect;
  });
}

describe("Tooltip positioning and timing", () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  const setup = () =>
    render(
      <Tooltip label="Hello">
        <button type="button">info</button>
      </Tooltip>,
    );

  it("opens after the hover delay, rendered in document.body", () => {
    vi.useFakeTimers();
    const { container } = setup();
    fireEvent.mouseEnter(screen.getByRole("button"));
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(300);
    });
    const tip = screen.getByRole("tooltip");
    expect(tip.parentElement).toBe(document.body);
    expect(container).not.toContainElement(tip);
    fireEvent.mouseLeave(screen.getByRole("button"));
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });

  it("opens immediately on focus", () => {
    setup();
    act(() => {
      screen.getByRole("button").focus();
    });
    expect(screen.getByRole("tooltip")).toBeInTheDocument();
  });

  it("closes on scroll", () => {
    setup();
    act(() => {
      screen.getByRole("button").focus();
    });
    fireEvent.scroll(document.body);
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });

  it("flips to the bottom when there is no room on top", () => {
    stubRects({ top: 2, bottom: 30, left: 400, width: 40 }, { width: 80, height: 24 });
    setup();
    act(() => {
      screen.getByRole("button").focus();
    });
    expect(screen.getByRole("tooltip").style.top).toBe("36px");
  });

  it("stays on top when it fits", () => {
    stubRects({ top: 200, bottom: 230, left: 400, width: 40 }, { width: 80, height: 24 });
    setup();
    act(() => {
      screen.getByRole("button").focus();
    });
    expect(screen.getByRole("tooltip").style.top).toBe("170px");
  });

  it("clamps horizontally inside the viewport", () => {
    stubRects(
      { top: 200, bottom: 230, left: window.innerWidth - 10, width: 10 },
      { width: 120, height: 24 },
    );
    setup();
    act(() => {
      screen.getByRole("button").focus();
    });
    expect(screen.getByRole("tooltip").style.left).toBe(`${String(window.innerWidth - 8 - 120)}px`);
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

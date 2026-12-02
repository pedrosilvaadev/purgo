import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { HOLD_MS, HoldButton } from "./HoldButton";

function setup() {
  const onComplete = vi.fn();
  render(
    <HoldButton hint="Hold for 1.5 s" onComplete={onComplete}>
      Delete
    </HoldButton>,
  );
  return { onComplete, button: screen.getByRole("button", { name: "Delete" }) };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("HoldButton", () => {
  it("a single click does not fire", () => {
    const { onComplete, button } = setup();
    fireEvent.pointerDown(button);
    act(() => {
      vi.advanceTimersByTime(100);
    });
    fireEvent.pointerUp(button);
    fireEvent.click(button);
    act(() => {
      vi.advanceTimersByTime(HOLD_MS * 2);
    });
    expect(onComplete).not.toHaveBeenCalled();
  });

  it("holding for 1.5 s fires once", () => {
    const { onComplete, button } = setup();
    fireEvent.pointerDown(button);
    act(() => {
      vi.advanceTimersByTime(HOLD_MS - 1);
    });
    expect(onComplete).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(onComplete).toHaveBeenCalledTimes(1);

    fireEvent.pointerUp(button);
    fireEvent.pointerDown(button);
    act(() => {
      vi.advanceTimersByTime(HOLD_MS * 2);
    });
    expect(onComplete).toHaveBeenCalledTimes(1);
  });

  it("Esc cancels a hold in progress", () => {
    const { onComplete, button } = setup();
    fireEvent.pointerDown(button);
    act(() => {
      vi.advanceTimersByTime(HOLD_MS - 200);
    });
    fireEvent.keyDown(button, { key: "Escape" });
    act(() => {
      vi.advanceTimersByTime(HOLD_MS * 2);
    });
    expect(onComplete).not.toHaveBeenCalled();
  });

  it("releasing early or leaving the button cancels", () => {
    const { onComplete, button } = setup();
    fireEvent.pointerDown(button);
    act(() => {
      vi.advanceTimersByTime(HOLD_MS - 200);
    });
    fireEvent.pointerLeave(button);
    act(() => {
      vi.advanceTimersByTime(HOLD_MS * 2);
    });
    expect(onComplete).not.toHaveBeenCalled();
  });

  it("holding Space or Enter fires; a short press does not", () => {
    const { onComplete, button } = setup();
    fireEvent.keyDown(button, { key: " " });
    act(() => {
      vi.advanceTimersByTime(300);
    });
    fireEvent.keyUp(button, { key: " " });
    act(() => {
      vi.advanceTimersByTime(HOLD_MS * 2);
    });
    expect(onComplete).not.toHaveBeenCalled();

    fireEvent.keyDown(button, { key: "Enter" });
    fireEvent.keyDown(button, { key: "Enter", repeat: true });
    act(() => {
      vi.advanceTimersByTime(HOLD_MS);
    });
    expect(onComplete).toHaveBeenCalledTimes(1);
  });

  it("shows a progress bar while held and explains the gesture", () => {
    const { button } = setup();
    const bar = screen.getByTestId("hold-progress");
    expect(bar).toHaveStyle({ width: "0%" });
    fireEvent.pointerDown(button);
    expect(bar).toHaveStyle({ width: "100%" });
    expect(button).toHaveAccessibleDescription("Hold for 1.5 s");
  });

  it("does nothing when disabled", () => {
    const onComplete = vi.fn();
    render(
      <HoldButton hint="hint" disabled onComplete={onComplete}>
        Delete
      </HoldButton>,
    );
    fireEvent.pointerDown(screen.getByRole("button", { name: "Delete" }));
    act(() => {
      vi.advanceTimersByTime(HOLD_MS * 2);
    });
    expect(onComplete).not.toHaveBeenCalled();
  });
});

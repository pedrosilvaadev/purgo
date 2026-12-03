import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ProgressBar } from "./ProgressBar";

describe("ProgressBar", () => {
  it("exposes the value of a determinate bar", () => {
    render(<ProgressBar label="Progress" value={0.256} />);
    const bar = screen.getByRole("progressbar", { name: "Progress" });
    expect(bar).toHaveAttribute("aria-valuenow", "26");
    expect(bar).toHaveAttribute("aria-valuemin", "0");
    expect(bar).toHaveAttribute("aria-valuemax", "100");
  });

  it("clamps out-of-range values", () => {
    render(<ProgressBar label="Progress" value={3} />);
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "100");
  });

  it("omits aria-valuenow and animates when indeterminate", () => {
    const { container } = render(<ProgressBar label="Progress" value={null} />);
    const bar = screen.getByRole("progressbar");
    expect(bar).not.toHaveAttribute("aria-valuenow");
    const fill = container.querySelector("[data-indeterminate]");
    expect(fill).toHaveClass("animate-indeterminate", "motion-reduce:animate-none");
  });

  it("is indeterminate when no value is given", () => {
    render(<ProgressBar label="Progress" />);
    expect(screen.getByRole("progressbar")).not.toHaveAttribute("aria-valuenow");
  });

  it("can be a meter", () => {
    render(<ProgressBar role="meter" label="Usage" value={0.5} />);
    expect(screen.getByRole("meter", { name: "Usage" })).toHaveAttribute("aria-valuenow", "50");
  });
});

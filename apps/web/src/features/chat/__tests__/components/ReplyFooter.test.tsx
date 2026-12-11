import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import ReplyFooter from "../../components/ReplyFooter";

describe("ReplyFooter rating", () => {
  it("offers thumbs up and down and reports the choice", () => {
    const onRate = vi.fn();
    render(<ReplyFooter text="hi" usage={null} at={null} onRate={onRate} />);
    fireEvent.click(screen.getByRole("button", { name: "Good reply" }));
    expect(onRate).toHaveBeenCalledWith("up");
    fireEvent.click(screen.getByRole("button", { name: "Bad reply" }));
    expect(onRate).toHaveBeenCalledWith("down");
  });

  it("shows the rating and clears it when pressed again", () => {
    const onRate = vi.fn();
    render(<ReplyFooter text="hi" usage={null} at={null} rating="up" onRate={onRate} />);
    const up = screen.getByRole("button", { name: "Good reply" });
    expect(up).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "Bad reply" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    fireEvent.click(up);
    expect(onRate).toHaveBeenCalledWith(null);
  });

  it("shows no rating without a handler", () => {
    render(<ReplyFooter text="hi" usage={null} at={null} />);
    expect(screen.queryByRole("button", { name: "Good reply" })).toBeNull();
  });
});

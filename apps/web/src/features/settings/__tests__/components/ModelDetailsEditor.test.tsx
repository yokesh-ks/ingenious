import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { noDetails } from "@/test/catalog";
import ModelDetailsEditor from "../../components/ModelDetailsEditor";

function setup() {
  const onChange = vi.fn();
  render(<ModelDetailsEditor label="Details" details={undefined} onChange={onChange} />);
  return onChange;
}

describe("ModelDetailsEditor", () => {
  it("starts with every figure unknown", () => {
    setup();
    expect(screen.getByLabelText("Context limit (tokens)")).toHaveValue("");
    expect(screen.getByLabelText("Images")).toHaveValue("");
  });

  it("marks text that is not a figure and keeps it out of the model", async () => {
    const onChange = setup();
    const context = screen.getByLabelText("Context limit (tokens)");
    await userEvent.type(context, "1.5");
    expect(context).toHaveAttribute("aria-invalid", "true");
    await userEvent.type(screen.getByLabelText(/^Input price/), "-1");
    const priced = onChange.mock.calls.map(([d]) => d?.input_price);
    expect(priced.every((p) => p === undefined || p === null)).toBe(true);
  });

  it("stores a price in dollars per million tokens as millionths of a dollar", async () => {
    const onChange = setup();
    await userEvent.type(screen.getByLabelText(/^Cache read price/), "0.075");
    expect(onChange).toHaveBeenLastCalledWith({
      ...noDetails,
      cache_read_price: { value: 75_000, source: { kind: "user", name: "You", date: null } },
    });
  });

  it("clears the details when the last figure is blanked", async () => {
    const onChange = setup();
    await userEvent.selectOptions(screen.getByLabelText("Reasoning effort"), "no");
    await userEvent.selectOptions(screen.getByLabelText("Reasoning effort"), "");
    expect(onChange).toHaveBeenLastCalledWith(undefined);
  });
});

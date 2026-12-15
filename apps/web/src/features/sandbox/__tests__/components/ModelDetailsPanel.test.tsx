import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { noDetails, opusDetails } from "@/test/catalog";
import ModelDetailsPanel from "../../components/ModelDetailsPanel";

const advanced = () => screen.getByRole("button", { name: "Advanced" });

describe("ModelDetailsPanel", () => {
  it("keeps Advanced collapsed by default", () => {
    render(<ModelDetailsPanel details={opusDetails} />);
    expect(advanced()).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("Max output")).not.toBeInTheDocument();
  });

  it("opens Advanced by mouse and shows the rest of the figures", async () => {
    render(<ModelDetailsPanel details={opusDetails} />);
    await userEvent.click(advanced());
    expect(advanced()).toHaveAttribute("aria-expanded", "true");
    const section = screen.getByRole("region", { name: "Model details" });
    expect(section).toHaveTextContent("Max output128K tokens");
    expect(section).toHaveTextContent("Cache read$0.20");
    expect(section).toHaveTextContent("Cache writeUnknown");
    expect(section).toHaveTextContent("ToolsYes");
    expect(section).toHaveTextContent("ImagesYes");
    expect(section).toHaveTextContent("Reasoning effortUnknown");
  });

  it("opens Advanced from the keyboard", async () => {
    render(<ModelDetailsPanel details={opusDetails} />);
    await userEvent.tab();
    expect(advanced()).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByText("Max output")).toBeInTheDocument();
    await userEvent.keyboard(" ");
    expect(screen.queryByText("Max output")).not.toBeInTheDocument();
  });

  it("shows Unknown for every figure of a model no source knows", async () => {
    render(<ModelDetailsPanel details={noDetails} />);
    await userEvent.click(advanced());
    for (const label of [
      "Context",
      "Input",
      "Output",
      "Max output",
      "Cache read",
      "Cache write",
      "Tools",
      "Images",
      "Reasoning effort",
    ]) {
      expect(screen.getByText(label).nextSibling).toHaveTextContent("Unknown");
    }
    expect(screen.queryByText(/Free/)).not.toBeInTheDocument();
  });
});

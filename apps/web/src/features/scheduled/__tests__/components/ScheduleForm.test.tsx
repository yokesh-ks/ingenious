import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { catalog } from "@/test/catalog";
import ScheduleForm from "../../components/ScheduleForm";

async function fillNameAndPrompt() {
  await userEvent.type(screen.getByLabelText("Name"), "Morning digest");
  await userEvent.type(screen.getByLabelText("Prompt"), "Summarise the news");
}

describe("ScheduleForm", () => {
  it("creates a daily schedule at 09:00 with the default model", async () => {
    const onSubmit = vi.fn();
    render(<ScheduleForm catalog={catalog} onSubmit={onSubmit} onCancel={vi.fn()} />);
    const create = screen.getByRole("button", { name: "Create schedule" });
    expect(create).toBeDisabled();
    await fillNameAndPrompt();
    await userEvent.click(create);
    expect(onSubmit).toHaveBeenCalledWith({
      name: "Morning digest",
      prompt: "Summarise the news",
      rule: { kind: "daily", hour: 9, minute: 0 },
      model: catalog.default,
    });
  });

  it("builds hourly, weekly and cron rules", async () => {
    const onSubmit = vi.fn();
    render(<ScheduleForm catalog={catalog} onSubmit={onSubmit} onCancel={vi.fn()} />);
    await fillNameAndPrompt();
    const repeat = screen.getByLabelText("Repeat");
    const create = screen.getByRole("button", { name: "Create schedule" });

    await userEvent.selectOptions(repeat, "hourly");
    const minute = screen.getByLabelText("Minutes past the hour");
    await userEvent.clear(minute);
    await userEvent.type(minute, "15");
    await userEvent.click(create);
    expect(onSubmit).toHaveBeenLastCalledWith(
      expect.objectContaining({ rule: { kind: "hourly", minute: 15 } }),
    );

    await userEvent.selectOptions(repeat, "weekly");
    await userEvent.selectOptions(screen.getByLabelText("Day"), "Friday");
    await userEvent.click(create);
    expect(onSubmit).toHaveBeenLastCalledWith(
      expect.objectContaining({ rule: { kind: "weekly", weekday: 5, hour: 9, minute: 0 } }),
    );

    await userEvent.selectOptions(repeat, "cron");
    expect(create).toBeDisabled();
    await userEvent.type(screen.getByLabelText("Cron expression"), "*/30 * * * *");
    await userEvent.click(create);
    expect(onSubmit).toHaveBeenLastCalledWith(
      expect.objectContaining({ rule: { kind: "cron", expression: "*/30 * * * *" } }),
    );
  });

  it("lets the model be chosen", async () => {
    const onSubmit = vi.fn();
    render(<ScheduleForm catalog={catalog} onSubmit={onSubmit} onCancel={vi.fn()} />);
    await fillNameAndPrompt();
    await userEvent.click(screen.getByRole("button", { name: /model:/i }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: "Echo" }));
    await userEvent.click(screen.getByRole("button", { name: "Create schedule" }));
    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({ model: { provider: "stub", model: "echo", effort: "high" } }),
    );
  });

  it("shows why saving failed", () => {
    render(
      <ScheduleForm
        catalog={catalog}
        onSubmit={vi.fn()}
        onCancel={vi.fn()}
        error="minute 75 is out of range 0–59"
      />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("out of range");
  });
});

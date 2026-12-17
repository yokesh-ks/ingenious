import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ChatFolder, Schedule } from "@/api/types";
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
      folder_id: null,
    });
    expect(screen.queryByLabelText("Chat folder")).not.toBeInTheDocument();
  });

  it("files the runs' chats in a chosen chat folder, or in none", async () => {
    const folders: ChatFolder[] = [
      { id: "f1", name: "Reports", instruction: "", created_at: 1, files: [] },
    ];
    const onSubmit = vi.fn();
    const { rerender } = render(
      <ScheduleForm catalog={catalog} folders={folders} onSubmit={onSubmit} onCancel={vi.fn()} />,
    );
    await fillNameAndPrompt();
    await userEvent.selectOptions(screen.getByLabelText("Chat folder"), "Reports");
    await userEvent.click(screen.getByRole("button", { name: "Create schedule" }));
    expect(onSubmit).toHaveBeenLastCalledWith(expect.objectContaining({ folder_id: "f1" }));

    const schedule: Schedule = {
      id: "s1",
      name: "Morning digest",
      prompt: "Summarise the news",
      rule: { kind: "daily", hour: 9, minute: 0 },
      model: catalog.default ?? { provider: "stub", model: "echo", effort: "high" },
      folder_id: "f1",
      paused: false,
      created_at: 1,
      rule_set_at: 1,
      target: { kind: "new" },
      reserved_session_id: null,
      state: "active",
      ended_at: null,
      template: null,
      next_run_at: null,
    };
    rerender(
      <ScheduleForm
        key="edit"
        catalog={catalog}
        folders={folders}
        initial={schedule}
        onSubmit={onSubmit}
        onCancel={vi.fn()}
      />,
    );
    const picker = screen.getByLabelText("Chat folder");
    expect(picker).toHaveValue("f1");
    await userEvent.selectOptions(picker, "No folder");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(onSubmit).toHaveBeenLastCalledWith(expect.objectContaining({ folder_id: null }));
  });

  it("builds interval, weekly and cron rules", async () => {
    const onSubmit = vi.fn();
    render(<ScheduleForm catalog={catalog} onSubmit={onSubmit} onCancel={vi.fn()} />);
    await fillNameAndPrompt();
    const repeat = screen.getByLabelText("Runs");
    const create = screen.getByRole("button", { name: "Create schedule" });

    await userEvent.selectOptions(repeat, "every");
    const minutes = screen.getByLabelText("Every");
    await userEvent.clear(minutes);
    await userEvent.type(minutes, "15");
    await userEvent.click(create);
    expect(onSubmit).toHaveBeenLastCalledWith(
      expect.objectContaining({ rule: { kind: "every", seconds: 900 } }),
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

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { BrainIcon, WrenchIcon } from "lucide-react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import {
  isStepFailed,
  isStepSettled,
  Plan,
  Reasoning,
  type StepState,
  Subagent,
  stepStates,
  Task,
  Tool,
  Trace,
  toolStepState,
} from "../trace";

describe("step states", () => {
  it("has the seven shared states", () => {
    expect(stepStates).toEqual([
      "pending",
      "running",
      "complete",
      "error",
      "input-available",
      "output-available",
      "output-error",
    ]);
  });

  it("tells settled and failed steps apart", () => {
    const settled = stepStates.filter(isStepSettled);
    expect(settled).toEqual(["complete", "error", "output-available", "output-error"]);
    expect(stepStates.filter(isStepFailed)).toEqual(["error", "output-error"]);
  });

  it("maps a tool call's status and waiting card to a state", () => {
    expect(toolStepState({ status: "running" })).toBe("running");
    expect(toolStepState({ status: "running", waiting: true })).toBe("input-available");
    expect(toolStepState({ status: "done" })).toBe("output-available");
    expect(toolStepState({ status: "error" })).toBe("output-error");
  });
});

function Toggleable({ state }: { state: StepState }) {
  const [open, setOpen] = useState(false);
  return (
    <Tool
      state={state}
      icon={WrenchIcon}
      label="Run · ls"
      header={<span>Run</span>}
      open={open}
      onToggle={() => setOpen(!open)}
    >
      <p>output</p>
    </Tool>
  );
}

describe("TraceStep", () => {
  it("opens and closes its body from the header", async () => {
    render(<Toggleable state="output-available" />);
    const header = screen.getByRole("button", { name: "Run · ls" });
    expect(header).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("output")).not.toBeInTheDocument();
    await userEvent.click(header);
    expect(header).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("output")).toBeInTheDocument();
    header.focus();
    await userEvent.keyboard("{Enter}");
    expect(screen.queryByText("output")).not.toBeInTheDocument();
  });

  it("marks each kind and state on the step", () => {
    const common = {
      icon: BrainIcon,
      header: "step",
      open: false,
      onToggle: () => {},
    };
    const { container } = render(
      <Trace>
        <Reasoning {...common} label="a" state="complete" />
        <Plan {...common} label="b" state="running" />
        <Task {...common} label="c" state="pending" />
        <Subagent {...common} label="d" state="error" />
      </Trace>,
    );
    const steps = [...container.querySelectorAll("[data-slot=trace-step]")];
    expect(
      steps.map((s) => [s.getAttribute("data-kind"), s.getAttribute("data-step-state")]),
    ).toEqual([
      ["reasoning", "complete"],
      ["plan", "running"],
      ["task", "pending"],
      ["subagent", "error"],
    ]);
  });
});

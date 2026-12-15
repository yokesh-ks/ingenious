import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ProjectAgents } from "@/api/types";
import AgentPicker from "../../components/AgentPicker";

const agents: ProjectAgents = {
  agents: [
    {
      name: "reviewer",
      description: "Reviews changes",
      tools: ["read", "grep"],
      path: ".agents/agents/reviewer.md",
    },
    { name: "writer", description: "Writes docs", tools: null, path: ".agents/agents/writer.md" },
  ],
  problems: [{ path: ".agents/agents/broken.md", error: "the frontmatter has no description" }],
};

describe("AgentPicker", () => {
  it("is hidden in a project that defines no agent", () => {
    const { container } = render(
      <AgentPicker agent={null} agents={{ agents: [], problems: [] }} onChange={vi.fn()} />,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it("names the agent the session acts as", () => {
    render(<AgentPicker agent="reviewer" agents={agents} onChange={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Agent: reviewer" })).toBeInTheDocument();
  });

  it("lists the default agent, the project's agents with their tools, and broken files", async () => {
    render(<AgentPicker agent={null} agents={agents} onChange={vi.fn()} />);
    await userEvent.click(screen.getByRole("button", { name: "Agent: Default agent" }));
    const options = screen.getAllByRole("menuitemradio");
    expect(options.map((o) => o.textContent)).toEqual([
      expect.stringMatching(/^Default agent/),
      "reviewerReviews changes · read, grep",
      "writerWrites docs",
    ]);
    expect(options[0]).toHaveAttribute("aria-checked", "true");
    const broken = screen.getByRole("menuitem");
    expect(broken).toBeDisabled();
    expect(broken).toHaveTextContent(
      ".agents/agents/broken.md" + "the frontmatter has no description",
    );
  });

  it("reports the agent chosen, and null for the default agent", async () => {
    const onChange = vi.fn();
    const { rerender } = render(<AgentPicker agent={null} agents={agents} onChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: /agent:/i }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: /reviewer/ }));
    expect(onChange).toHaveBeenLastCalledWith("reviewer");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    rerender(<AgentPicker agent="reviewer" agents={agents} onChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: /agent:/i }));
    await userEvent.click(screen.getByRole("menuitemradio", { name: /default agent/i }));
    expect(onChange).toHaveBeenLastCalledWith(null);
  });

  it("cannot be opened while disabled", () => {
    render(<AgentPicker agent={null} agents={agents} onChange={vi.fn()} disabled />);
    expect(screen.getByRole("button", { name: /agent:/i })).toBeDisabled();
  });
});

import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { SandboxInfo } from "@/api/types";
import SandboxBadge from "../../components/SandboxBadge";

const info = (over: Partial<SandboxInfo> = {}): SandboxInfo => ({
  name: "sandbox-exec",
  active: true,
  writable: ["/Users/me/code/ingenious"],
  network: false,
  problem: null,
  use_my_browser: false,
  ...over,
});

describe("SandboxBadge", () => {
  it("shows the sandbox name and writable folders while the sandbox works", () => {
    render(<SandboxBadge sandbox={info()} />);
    const badge = screen.getByRole("group", { name: /sandbox/i });
    expect(badge).toHaveTextContent("sandbox-exec");
    expect(badge).toHaveTextContent("/Users/me/code/ingenious");
    expect(badge).toHaveTextContent(/network off/i);
  });

  it("says when the network is available", () => {
    render(<SandboxBadge sandbox={info({ network: true })} />);
    expect(screen.getByRole("group", { name: /sandbox/i })).toHaveTextContent(/network on/i);
  });

  it("says when the agent works in the user's own browser", () => {
    render(<SandboxBadge sandbox={info()} />);
    expect(screen.getByRole("group", { name: /sandbox/i })).not.toHaveTextContent(/your browser/i);
    render(<SandboxBadge sandbox={info({ use_my_browser: true })} />);
    expect(screen.getAllByRole("group", { name: /sandbox/i })[1]).toHaveTextContent(
      /your browser/i,
    );
  });

  it("warns when the sandbox is unavailable and says why", () => {
    render(
      <SandboxBadge
        sandbox={info({ name: "unavailable", active: false, problem: "install bubblewrap" })}
      />,
    );
    const badge = screen.getByRole("group", { name: /sandbox/i });
    expect(badge).toHaveTextContent(/sandbox unavailable/i);
    expect(badge).toHaveTextContent("install bubblewrap");
  });

  it("says when commands are not sandboxed", () => {
    render(<SandboxBadge sandbox={info({ name: "none", active: false })} />);
    expect(screen.getByRole("group", { name: /sandbox/i })).toHaveTextContent(/not sandboxed/i);
  });

  it("stays visible at every width", () => {
    render(<SandboxBadge sandbox={info({ name: "none", active: false })} />);
    expect(screen.getByRole("group", { name: /sandbox/i }).className).not.toMatch(/\bhidden\b/);
  });

  it("shows nothing until the sandbox is known", () => {
    const { container } = render(<SandboxBadge sandbox={null} />);
    expect(container).toBeEmptyDOMElement();
  });
});

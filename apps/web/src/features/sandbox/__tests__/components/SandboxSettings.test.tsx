import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { SandboxInfo } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import SandboxSettings from "../../components/SandboxSettings";

const info = (over: Partial<SandboxInfo> = {}): SandboxInfo => ({
  name: "bubblewrap",
  active: true,
  writable: ["/work/app"],
  network: false,
  problem: null,
  use_my_browser: false,
  ...over,
});

describe("SandboxSettings", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("shows Use my browser off by default, with a warning about sign-ins", () => {
    render(<SandboxSettings sandbox={info()} sessionId="s1" />);
    const toggle = screen.getByRole("switch", { name: /your own browser/i });
    expect(toggle).not.toBeChecked();
    expect(toggle).toHaveAccessibleDescription(/sign-ins/i);
    expect(toggle).toHaveAccessibleDescription(/approve each tab/i);
  });

  it("turns Use my browser on for the session and keeps its network setting", async () => {
    const fetch = fakeFetch({
      "PATCH /api/sessions/s1/sandbox": { body: info({ network: true, use_my_browser: true }) },
    });
    render(<SandboxSettings sandbox={info({ network: true })} sessionId="s1" />);
    await userEvent.click(screen.getByRole("switch", { name: /your own browser/i }));
    const [, init] = fetch.mock.calls[0];
    expect(JSON.parse(String(init?.body))).toEqual({ network: true, use_my_browser: true });
  });

  it("changes the network without touching Use my browser", async () => {
    const fetch = fakeFetch({
      "PATCH /api/sessions/s1/sandbox": { body: info({ network: true, use_my_browser: true }) },
    });
    render(<SandboxSettings sandbox={info({ use_my_browser: true })} sessionId="s1" />);
    expect(screen.getByRole("switch", { name: /your own browser/i })).toBeChecked();
    await userEvent.click(screen.getByRole("switch", { name: /network access/i }));
    const [, init] = fetch.mock.calls[0];
    expect(JSON.parse(String(init?.body))).toEqual({ network: true });
  });
});

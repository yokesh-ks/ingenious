import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import ShareSessionButton from "../../components/ShareSessionButton";

afterEach(() => vi.unstubAllGlobals());

describe("ShareSessionButton", () => {
  it("creates a read-only link to the session", async () => {
    const fetch = fakeFetch({
      "GET /api/sessions/s1/share": null,
      "POST /api/sessions/s1/share": { token: "tok", created_at: 1 },
    });
    render(<ShareSessionButton sessionId="s1" />);

    await userEvent.click(screen.getByRole("button", { name: "Share" }));
    expect(screen.getByText(/cannot send messages or answer approvals/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Create link" }));

    expect(await screen.findByRole("textbox", { name: "Share link" })).toHaveValue(
      `${window.location.origin}/shared/tok`,
    );
    expect(fetch.mock.calls.some(([, init]) => init?.method === "POST")).toBe(true);
  });

  it("revokes the session's link", async () => {
    const fetch = fakeFetch({
      "GET /api/sessions/s1/share": { token: "tok", created_at: 1 },
      "DELETE /api/sessions/s1/share": { status: 204, body: null },
    });
    render(<ShareSessionButton sessionId="s1" />);

    await userEvent.click(await screen.findByRole("button", { name: "Shared" }));
    await userEvent.click(screen.getByRole("button", { name: "Revoke link" }));

    expect(await screen.findByRole("button", { name: "Create link" })).toBeInTheDocument();
    expect(fetch.mock.calls.some(([, init]) => init?.method === "DELETE")).toBe(true);
  });
});

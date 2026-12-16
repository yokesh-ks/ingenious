import { render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import { FakeSocket, openSocket } from "@/test/fake-socket";
import SharedSessionPage from "../../components/SharedSessionPage";

beforeEach(() => {
  FakeSocket.reset();
  vi.stubGlobal("WebSocket", FakeSocket);
});
afterEach(() => {
  FakeSocket.reset();
  vi.unstubAllGlobals();
});

const about = { title: "Fix the build", project_name: "web", running: false };

describe("SharedSessionPage", () => {
  it("shows the session read-only, live, with no composer", async () => {
    fakeFetch({
      "GET /api/shared/tok": about,
      "GET /api/shared/tok/events": [
        { seq: 1, type: "user_message", session_id: "tok", text: "fix it", source: "human" },
      ],
    });
    render(<SharedSessionPage token="tok" />);

    expect(await screen.findByRole("heading", { name: "Fix the build" })).toBeInTheDocument();
    expect(screen.getByText("web")).toBeInTheDocument();
    expect(screen.getByText("Read-only")).toBeInTheDocument();
    expect(FakeSocket.latest().url).toMatch(/\/api\/shared\/tok\/ws$/);
    await openSocket(FakeSocket.latest());
    expect(await screen.findByText("fix it")).toBeInTheDocument();
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  });

  it("says when the link no longer works", async () => {
    fakeFetch({});
    render(<SharedSessionPage token="gone" />);
    expect(await screen.findByText("This link does not exist or was revoked.")).toBeInTheDocument();
  });
});

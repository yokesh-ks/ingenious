import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import RemoteSessionBadge from "../../components/RemoteSessionBadge";

afterEach(() => vi.unstubAllGlobals());

const remote = { target: "me@build-box", remote_session_id: "r1" };

describe("RemoteSessionBadge", () => {
  it("names the machine a session runs on", () => {
    render(<RemoteSessionBadge sessionId="s1" remote={remote} />);
    expect(screen.getByRole("group", { name: "Remote machine" })).toHaveTextContent(
      "Runs on me@build-box",
    );
  });

  it("shows nothing for a session that runs here", () => {
    const { container } = render(<RemoteSessionBadge sessionId="s1" remote={null} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("resumes the session on this machine", async () => {
    const fetch = fakeFetch({ "POST /api/sessions/s1/resume-here": { id: "s1" } });
    const onResumed = vi.fn();
    render(<RemoteSessionBadge sessionId="s1" remote={remote} onResumed={onResumed} />);

    await userEvent.click(screen.getByRole("button", { name: "Resume here" }));

    await vi.waitFor(() => expect(onResumed).toHaveBeenCalled());
    expect(String(fetch.mock.calls[0][0])).toBe("/api/sessions/s1/resume-here");
  });

  it("cannot resume while a turn runs", () => {
    render(<RemoteSessionBadge sessionId="s1" remote={remote} running />);
    expect(screen.getByRole("button", { name: "Resume here" })).toBeDisabled();
  });
});

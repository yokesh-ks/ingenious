import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import RemoteSessionBadge from "../../components/RemoteSessionBadge";

describe("RemoteSessionBadge", () => {
  it("names the machine a session runs on", () => {
    render(<RemoteSessionBadge remote={{ target: "me@build-box", remote_session_id: "r1" }} />);
    expect(screen.getByRole("group", { name: "Remote machine" })).toHaveTextContent(
      "Runs on me@build-box",
    );
  });

  it("shows nothing for a session that runs here", () => {
    const { container } = render(<RemoteSessionBadge remote={null} />);
    expect(container).toBeEmptyDOMElement();
  });
});

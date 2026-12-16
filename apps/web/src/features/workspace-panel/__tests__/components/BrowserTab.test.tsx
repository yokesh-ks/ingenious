import { act, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { createFakeSocket, FakeSocket } from "@/test/fake-socket";
import BrowserTab from "../../components/BrowserTab";

const frame = (session: string, url: string, data: string) =>
  JSON.stringify({ type: "browser_frame", session_id: session, url, data });

describe("BrowserTab", () => {
  beforeEach(() => FakeSocket.reset());

  it("attaches to the session and shows each frame with its address", () => {
    render(<BrowserTab sessionId="s1" watching using={false} createSocket={createFakeSocket} />);
    expect(screen.getByText("The agent's browser shows here when it opens a page.")).toBeVisible();
    const socket = FakeSocket.latest();
    act(() => socket.open());
    expect(socket.sent.map((m) => JSON.parse(m))).toEqual([
      { type: "browser_attach", session_id: "s1" },
    ]);

    act(() => socket.emitRaw(frame("other", "https://other.test/", "b3RoZXI=")));
    expect(screen.queryByRole("img")).toBeNull();

    act(() => socket.emitRaw(frame("s1", "https://example.com/", "/9j/AA==")));
    expect(screen.getByRole("img")).toHaveAttribute("src", "data:image/jpeg;base64,/9j/AA==");
    expect(screen.getByRole("textbox", { name: "Address" })).toHaveValue("https://example.com/");
    expect(screen.getByRole("textbox", { name: "Address" })).toHaveAttribute("readonly");

    act(() => socket.emitRaw(frame("s1", "https://example.com/next", "/9j/AQ==")));
    expect(screen.getByRole("img")).toHaveAttribute("src", "data:image/jpeg;base64,/9j/AQ==");
    expect(screen.getByRole("textbox", { name: "Address" })).toHaveValue(
      "https://example.com/next",
    );
  });

  it("says the agent is using the browser", () => {
    render(<BrowserTab sessionId="s1" watching using createSocket={createFakeSocket} />);
    expect(screen.getByText("Agent is using the browser")).toBeVisible();
    expect(screen.getByText("The agent is using the browser. Its page shows here.")).toBeVisible();
  });

  it("stops watching when hidden or closed, which only closes its own socket", () => {
    const { rerender, unmount } = render(
      <BrowserTab sessionId="s1" watching using={false} createSocket={createFakeSocket} />,
    );
    const socket = FakeSocket.latest();
    rerender(
      <BrowserTab sessionId="s1" watching={false} using={false} createSocket={createFakeSocket} />,
    );
    expect(socket.closed).toBe(true);
    rerender(<BrowserTab sessionId="s1" watching using={false} createSocket={createFakeSocket} />);
    expect(FakeSocket.instances).toHaveLength(2);
    unmount();
    expect(FakeSocket.latest().closed).toBe(true);
  });
});

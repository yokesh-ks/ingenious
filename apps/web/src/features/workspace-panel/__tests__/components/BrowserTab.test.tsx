import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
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

  it("takes control, sends clicks and keys in the frame's pixels, and hands back", async () => {
    const { rerender } = render(
      <BrowserTab sessionId="s1" watching using={false} createSocket={createFakeSocket} />,
    );
    const socket = FakeSocket.latest();
    act(() => socket.open());
    act(() => socket.emitRaw(frame("s1", "https://example.com/login", "/9j/AA==")));
    const sent = () => socket.sent.map((m) => JSON.parse(m));

    await userEvent.click(screen.getByRole("button", { name: "Take control" }));
    expect(sent().at(-1)).toEqual({ type: "browser_control", session_id: "s1", action: "take" });

    // The session log says the user took it; the tab follows.
    rerender(
      <BrowserTab sessionId="s1" watching using controlled createSocket={createFakeSocket} />,
    );
    expect(screen.getByText(/You have control/)).toBeVisible();
    const img = screen.getByRole("img");
    Object.defineProperty(img, "naturalWidth", { value: 1280 });
    Object.defineProperty(img, "naturalHeight", { value: 720 });
    img.getBoundingClientRect = () =>
      ({ left: 0, top: 0, width: 640, height: 360, right: 640, bottom: 360 }) as DOMRect;

    fireEvent.pointerDown(img, { clientX: 100, clientY: 50, button: 0, detail: 1 });
    expect(sent().at(-1)).toEqual({
      type: "browser_input",
      session_id: "s1",
      input: {
        kind: "mouse",
        event: "down",
        x: 200,
        y: 100,
        width: 1280,
        height: 720,
        button: "left",
        click_count: 1,
        delta_x: 0,
        delta_y: 0,
        modifiers: 0,
      },
    });

    fireEvent.keyDown(screen.getByRole("application"), { key: "a", code: "KeyA", keyCode: 65 });
    expect(sent().at(-1)).toEqual({
      type: "browser_input",
      session_id: "s1",
      input: {
        kind: "key",
        event: "down",
        key: "a",
        code: "KeyA",
        text: "a",
        key_code: 65,
        modifiers: 0,
      },
    });

    await userEvent.click(screen.getByRole("button", { name: "Hand back" }));
    expect(sent().at(-1)).toEqual({
      type: "browser_control",
      session_id: "s1",
      action: "hand_back",
    });
  });

  it("sends nothing from the frame without control, and cannot take an empty browser", () => {
    render(<BrowserTab sessionId="s1" watching using={false} createSocket={createFakeSocket} />);
    expect(screen.getByRole("button", { name: "Take control" })).toBeDisabled();
    const socket = FakeSocket.latest();
    act(() => socket.open());
    act(() => socket.emitRaw(frame("s1", "https://example.com/", "/9j/AA==")));
    fireEvent.pointerDown(screen.getByRole("img"), { clientX: 1, clientY: 1 });
    expect(socket.sent).toHaveLength(1);
  });
});

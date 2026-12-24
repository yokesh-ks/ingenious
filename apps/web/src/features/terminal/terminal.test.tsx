import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HostProvider } from "@/host";
import { fakePlatform, PlatformProvider } from "@/platform";
import { fakeHost } from "@/test/fake-host";
import { TerminalTabs } from "./terminal-tabs";
import { OutputBatcher, type TerminalSocket } from "./terminal-view";

/** A stand-in for xterm.js, which jsdom cannot draw. */
const { terminals, FakeTerminal } = vi.hoisted(() => {
  const made: Array<InstanceType<typeof Stand>> = [];
  class Stand {
    cols = 80;
    rows = 24;
    options: Record<string, unknown> = {};
    written: Array<string | Uint8Array> = [];
    dataListeners: Array<(data: string) => void> = [];
    keyHandler: ((event: KeyboardEvent) => boolean) | null = null;
    selection = "";
    constructor(options: Record<string, unknown>) {
      this.options = options;
      made.push(this);
    }
    loadAddon() {}
    open() {}
    focus() {}
    dispose() {}
    write(data: string | Uint8Array) {
      this.written.push(data);
    }
    onData(listener: (data: string) => void) {
      this.dataListeners.push(listener);
      return { dispose: () => undefined };
    }
    onResize() {
      return { dispose: () => undefined };
    }
    attachCustomKeyEventHandler(handler: (event: KeyboardEvent) => boolean) {
      this.keyHandler = handler;
    }
    getSelection() {
      return this.selection;
    }
  }
  return { terminals: made, FakeTerminal: Stand };
});
type FakeTerminal = InstanceType<typeof FakeTerminal>;
vi.mock("@xterm/xterm", () => ({ Terminal: FakeTerminal }));
vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    fit() {}
  },
}));

class FakeTerminalSocket implements TerminalSocket {
  static all: FakeTerminalSocket[] = [];
  binaryType = "blob";
  readyState = 0;
  sent: string[] = [];
  closed = false;
  onopen: ((event: Event) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  constructor(readonly url: string) {
    FakeTerminalSocket.all.push(this);
  }
  accept() {
    this.readyState = 1;
    this.onopen?.(new Event("open"));
  }
  output(text: string) {
    this.onmessage?.(new MessageEvent("message", { data: new TextEncoder().encode(text).buffer }));
  }
  notice(value: unknown) {
    this.onmessage?.(new MessageEvent("message", { data: JSON.stringify(value) }));
  }
  send(data: string) {
    this.sent.push(data);
  }
  close() {
    this.closed = true;
  }
}
const connect = (url: string) => new FakeTerminalSocket(url);

function setup() {
  const host = fakeHost({ "DELETE /api/sessions/s1/terminal": () => undefined });
  const platform = fakePlatform();
  render(
    <PlatformProvider platform={platform.platform}>
      <HostProvider client={host.client()}>
        <TerminalTabs base="/api/sessions/s1" connect={connect} />
      </HostProvider>
    </PlatformProvider>,
  );
  return { host, platform };
}

describe("terminals", () => {
  beforeEach(() => {
    terminals.length = 0;
    FakeTerminalSocket.all = [];
    vi.stubGlobal("requestAnimationFrame", (flush: () => void) => setTimeout(flush, 0));
  });
  afterEach(() => vi.unstubAllGlobals());

  it("attaches to the host terminal, sends its size, keys and copies the selection", async () => {
    const { platform } = setup();
    await waitFor(() => expect(FakeTerminalSocket.all).toHaveLength(1));
    const socket = FakeTerminalSocket.all[0] as FakeTerminalSocket;
    expect(socket.url).toBe("ws://host.test/api/sessions/s1/terminal?tab=1");
    expect(socket.binaryType).toBe("arraybuffer");
    act(() => socket.accept());
    expect(socket.sent.map((s) => JSON.parse(s))).toContainEqual({
      type: "resize",
      cols: 80,
      rows: 24,
    });
    const terminal = terminals[0] as FakeTerminal;
    act(() => terminal.dataListeners.forEach((l) => l("ls\r")));
    expect(socket.sent.map((s) => JSON.parse(s))).toContainEqual({ type: "input", data: "ls\r" });
    act(() => socket.output("hello\r\n"));
    await waitFor(() => expect(terminal.written).toHaveLength(1));
    terminal.selection = "hello";
    const passed = terminal.keyHandler?.(
      new KeyboardEvent("keydown", { key: "C", ctrlKey: true, shiftKey: true }),
    );
    expect(passed).toBe(false);
    expect(platform.calls).toContainEqual(["copyText", "hello"]);
  });

  it("says when the shell ends", async () => {
    setup();
    await waitFor(() => expect(FakeTerminalSocket.all).toHaveLength(1));
    const socket = FakeTerminalSocket.all[0] as FakeTerminalSocket;
    act(() => socket.accept());
    act(() => socket.notice({ type: "exit" }));
    expect(
      await screen.findByText("The shell ended. Open a new terminal to carry on."),
    ).toBeInTheDocument();
  });

  it("opens more terminals in tabs and ends one on the host when closed", async () => {
    const { host } = setup();
    await userEvent.click(screen.getByRole("button", { name: "New terminal" }));
    expect(screen.getByRole("tab", { name: "Terminal 2" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await waitFor(() =>
      expect(FakeTerminalSocket.all.map((s) => s.url.split("tab=")[1])).toEqual(["1", "2"]),
    );
    await userEvent.click(screen.getByRole("button", { name: "Close terminal 2" }));
    expect(screen.queryByRole("tab", { name: "Terminal 2" })).not.toBeInTheDocument();
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "DELETE")?.path).toBe("/api/sessions/s1/terminal"),
    );
    expect(FakeTerminalSocket.all[1]?.closed).toBe(true);
  });
});

describe("output batching", () => {
  it("writes a 10,000-line flood in one go per frame", () => {
    const writes: Uint8Array[] = [];
    let flush: (() => void) | null = null;
    const batcher = new OutputBatcher(
      (data) => writes.push(data),
      (next) => {
        flush = next;
      },
    );
    const encoder = new TextEncoder();
    for (let i = 0; i < 10_000; i++) batcher.push(encoder.encode(`line ${i}\r\n`));
    expect(writes).toHaveLength(0);
    (flush as (() => void) | null)?.();
    expect(writes).toHaveLength(1);
    expect(new TextDecoder().decode(writes[0]).split("\r\n")).toHaveLength(10_001);
  });
});

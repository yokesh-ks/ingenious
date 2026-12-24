import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { EventSocket, HostProvider, LiveProvider } from "@/host";
import { fakePlatform, PlatformProvider } from "@/platform";
import { fakeHost } from "@/test/fake-host";
import { FakeSocket } from "@/test/fake-socket";
import { framePoint, keyCode, keyText, modifierBits } from "./browser";
import { WorkspacePanel } from "./panel";
import { previewOf, zoomStep } from "./preview";
import { flatten } from "./tree";

const BASE = "/api/sessions/s1";
const sent = () => FakeSocket.latest().sent.map((s) => JSON.parse(s));

function setup(
  routes: Parameters<typeof fakeHost>[0],
  browser = { controlled: false, using: false },
) {
  const host = fakeHost(routes);
  const socket = new EventSocket({
    url: "ws://h/ws",
    open: FakeSocket.open,
    backoff: () => 0,
    batchMs: 0,
  });
  render(
    <PlatformProvider platform={fakePlatform().platform}>
      <HostProvider client={host.client()}>
        <LiveProvider socket={socket}>
          <WorkspacePanel base={BASE} sessionId="s1" browser={browser} />
        </LiveProvider>
      </HostProvider>
    </PlatformProvider>,
  );
  return host;
}

const many = (n: number) => ({
  entries: Array.from({ length: n }, (_, i) => ({
    name: `file-${String(i).padStart(5, "0")}.ts`,
    kind: "file",
  })),
  truncated: false,
});

describe("workspace panel", () => {
  beforeEach(() => {
    FakeSocket.all = [];
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(600);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(500);
  });
  afterEach(() => vi.restoreAllMocks());

  it("draws only the visible rows of a 20,000 entry folder", async () => {
    setup({ "GET /api/sessions/s1/directory": () => many(20_000) });
    const tree = await screen.findByRole("list", { name: "Files" });
    expect(await within(tree).findByText("file-00000.ts")).toBeInTheDocument();
    expect(within(tree).getAllByRole("listitem").length).toBeLessThan(100);
  });

  it("opens folders as they are needed, then edits and saves a file", async () => {
    const host = setup({
      "GET /api/sessions/s1/directory": ({ url }) =>
        url.searchParams.get("path") === "src"
          ? { entries: [{ name: "main.ts", kind: "file" }], truncated: false }
          : {
              entries: [
                { name: "src", kind: "directory" },
                { name: "README.md", kind: "file" },
              ],
              truncated: false,
            },
      "GET /api/sessions/s1/file": () => ({ path: "src/main.ts", content: "let a = 1;" }),
      "PUT /api/sessions/s1/file": ({ body }) => body,
    });
    await userEvent.click(await screen.findByRole("button", { name: "src" }));
    await userEvent.click(await screen.findByRole("button", { name: "main.ts" }));
    const editor = await screen.findByRole("textbox", { name: "Contents of src/main.ts" });
    await userEvent.type(editor, "{End} // one");
    expect(screen.getByText("Unsaved changes")).toBeInTheDocument();
    fireEvent.keyDown(editor, { key: "s", ctrlKey: true });
    await waitFor(() =>
      expect(host.calls.find((c) => c.method === "PUT")?.body).toEqual({
        path: "src/main.ts",
        content: "let a = 1; // one",
      }),
    );
    expect(await screen.findByText("Saved.")).toBeInTheDocument();
  });

  it("searches the files and opens a match", async () => {
    setup({
      "GET /api/sessions/s1/search": ({ url }) => ({
        matches: [{ path: "src/a.ts", line: 3, text: `const ${url.searchParams.get("q")} = 1;` }],
        truncated: false,
      }),
      "GET /api/sessions/s1/file": () => ({ path: "src/a.ts", content: "a\nb\nconst x = 1;" }),
    });
    await userEvent.click(screen.getByRole("tab", { name: "Search" }));
    await userEvent.type(screen.getByRole("searchbox", { name: "Search in files" }), "needle");
    expect(await screen.findByText("1 match in 1 files")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: /src\/a.ts:3/ }));
    expect(
      await screen.findByRole("textbox", { name: "Contents of src/a.ts" }),
    ).toBeInTheDocument();
  });

  it("stages and discards changes", async () => {
    const change = {
      path: "a.ts",
      staged: false,
      unstaged: true,
      untracked: false,
      diff: "@@ -1 +1 @@\n-a\n+b",
      additions: 1,
      deletions: 1,
    };
    const host = setup({
      "GET /api/sessions/s1/git/changes": () => [change],
      "GET /api/sessions/s1/git/status": () => ({
        branch: "main",
        detached: false,
        staged: 0,
        changed: 1,
      }),
      "POST /api/sessions/s1/git/stage": () => [{ ...change, staged: true, unstaged: false }],
      "POST /api/sessions/s1/git/discard": () => [],
    });
    await userEvent.click(screen.getByRole("tab", { name: "Changes" }));
    await userEvent.click(await screen.findByRole("button", { name: "a.ts" }));
    expect(await screen.findByRole("radiogroup", { name: "Diff layout" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Stage" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path.endsWith("/git/stage"))?.body).toEqual({
        path: "a.ts",
        staged: true,
      }),
    );
    expect(await screen.findByRole("button", { name: "Unstage" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Discard the changes to a.ts" }));
    await userEvent.click(
      within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Discard" }),
    );
    expect(await screen.findByText("No uncommitted changes.")).toBeInTheDocument();
  });

  it("shows a document's pages drawn by the host", async () => {
    setup({
      "GET /api/sessions/s1/directory": () => ({
        entries: [{ name: "spec.pdf", kind: "file" }],
        truncated: false,
      }),
      "GET /api/sessions/s1/file/pdf": () => ({
        pages: [
          { width: 600, height: 800 },
          { width: 600, height: 800 },
        ],
        missing_fonts: [],
      }),
    });
    await userEvent.click(await screen.findByRole("button", { name: "spec.pdf" }));
    const page = await screen.findByRole("img", { name: "Page 1" });
    expect(page.getAttribute("src")).toContain(
      "/api/sessions/s1/file/pdf/page?path=spec.pdf&page=1",
    );
    await userEvent.click(screen.getByRole("button", { name: "Next page" }));
    expect(screen.getByText("Page 2 of 2")).toBeInTheDocument();
  });

  it("streams the agent's browser and sends input once you take control", async () => {
    const browser = { controlled: false, using: true };
    const { rerender } = render(<></>);
    const host = fakeHost({});
    const socket = new EventSocket({
      url: "ws://h/ws",
      open: FakeSocket.open,
      backoff: () => 0,
      batchMs: 0,
    });
    const panel = (b: typeof browser) => (
      <PlatformProvider platform={fakePlatform().platform}>
        <HostProvider client={host.client()}>
          <LiveProvider socket={socket}>
            <WorkspacePanel base={BASE} sessionId="s1" browser={b} />
          </LiveProvider>
        </HostProvider>
      </PlatformProvider>
    );
    rerender(panel(browser));
    await userEvent.click(screen.getByRole("tab", { name: "Browser" }));
    await waitFor(() => expect(FakeSocket.all.length).toBe(1));
    act(() => FakeSocket.latest().accept());
    await waitFor(() =>
      expect(sent()).toContainEqual({ type: "browser_attach", session_id: "s1" }),
    );
    act(() =>
      FakeSocket.latest().receive({
        type: "browser_frame",
        session_id: "s1",
        url: "https://example.com",
        data: "AAAA",
      }),
    );
    expect(
      await screen.findByRole("img", { name: "The agent's browser showing https://example.com" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Address" })).toHaveValue("https://example.com");
    await userEvent.click(screen.getByRole("button", { name: "Take control" }));
    expect(sent()).toContainEqual({ type: "browser_control", session_id: "s1", action: "take" });
    rerender(panel({ controlled: true, using: true }));
    const surface = screen.getByRole("application", { name: "The agent's page" });
    fireEvent.keyDown(surface, { key: "a", code: "KeyA" });
    expect(sent()).toContainEqual(
      expect.objectContaining({
        type: "browser_input",
        input: expect.objectContaining({ kind: "key", key: "a", text: "a", key_code: 65 }),
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Hand back" }));
    expect(sent()).toContainEqual({
      type: "browser_control",
      session_id: "s1",
      action: "hand_back",
    });
  });

  it("reveals a hidden .env value only when asked", async () => {
    const host = setup({
      "GET /api/sessions/s1/inspect": () => ({ env_files: [".env"], sqlite_files: [] }),
      "GET /api/sessions/s1/inspect/env": () => ({
        path: ".env",
        entries: [{ key: "TOKEN", length: 6 }],
      }),
      "GET /api/sessions/s1/inspect/env/value": () => ({ key: "TOKEN", value: "s3cret" }),
    });
    await userEvent.click(screen.getByRole("tab", { name: "Inspect" }));
    expect(await screen.findByText("Hidden value, 6 characters")).toBeInTheDocument();
    expect(host.calls.some((c) => c.path.endsWith("/env/value"))).toBe(false);
    await userEvent.click(screen.getByRole("button", { name: "Show" }));
    expect(await screen.findByText("s3cret")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Hide" }));
    expect(screen.queryByText("s3cret")).not.toBeInTheDocument();
  });
});

describe("workspace helpers", () => {
  it("puts folders first and opens only the open ones", () => {
    const listings = new Map([
      [
        "",
        {
          entries: [
            { name: "z.ts", kind: "file" as const },
            { name: "lib", kind: "directory" as const },
          ],
          truncated: false,
        },
      ],
      ["lib", { entries: [{ name: "x.ts", kind: "file" as const }], truncated: true }],
    ]);
    const rows = flatten(listings, new Set(["lib"]));
    expect(
      rows.map((r) => (r.kind === "entry" ? `${r.depth}:${r.name}` : `${r.depth}:note`)),
    ).toEqual(["0:lib", "1:x.ts", "1:note", "0:z.ts"]);
  });

  it("knows which files are previews", () => {
    expect(previewOf("a.PDF")).toEqual({ kind: "pages", office: false });
    expect(previewOf("deck.pptx")).toEqual({ kind: "pages", office: true });
    expect(previewOf("data.csv")).toEqual({ kind: "table" });
    expect(previewOf("logo.svg")).toEqual({ kind: "picture" });
    expect(previewOf("main.rs")).toBeNull();
    expect(previewOf("Makefile")).toBeNull();
    expect(zoomStep(1, true)).toBe(1.25);
    expect(zoomStep(0.5, false)).toBe(0.5);
  });

  it("maps clicks and keys for the remote page", () => {
    expect(framePoint(50, 25, { width: 100, height: 50 }, { width: 1280, height: 800 })).toEqual({
      x: 640,
      y: 400,
    });
    expect(modifierBits({ altKey: true, ctrlKey: false, metaKey: false, shiftKey: true })).toBe(9);
    expect(keyText("Enter")).toBe("\r");
    expect(keyText("ArrowLeft")).toBeUndefined();
    expect(keyCode("ArrowLeft")).toBe(37);
    expect(keyCode("b")).toBe(66);
  });
});

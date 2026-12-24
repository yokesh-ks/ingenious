import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { workbenchBase } from "./workbench";

describe("workbench", () => {
  beforeEach(() => {
    FakeSocket.all = [];
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(600);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(500);
  });
  afterEach(() => vi.restoreAllMocks());

  it("opens a repository's file from its tree", async () => {
    expect(workbenchBase("a b")).toBe("/api/projects/a%20b");
    const { host } = renderApp("/repositories/p1", {
      "GET /api/repositories/p1": () => ({
        id: "p1",
        name: "api",
        path: "/work/api",
        last_opened_at: 1,
        missing: false,
        allow_network: false,
      }),
      "GET /api/projects/p1/directory": () => ({
        path: "",
        entries: [{ name: "README.md", kind: "file", size: 5 }],
        truncated: false,
      }),
      "GET /api/projects/p1/file": () => ({ path: "README.md", content: "hello" }),
    });
    expect(await screen.findByRole("heading", { level: 1, name: "api" })).toBeInTheDocument();
    expect(screen.getByText("Open a file from the tree to see it here.")).toBeInTheDocument();
    await userEvent.click(await screen.findByRole("button", { name: "README.md" }));
    await waitFor(() =>
      expect(host.calls.some((c) => c.path === "/api/projects/p1/file")).toBe(true),
    );
  });
});

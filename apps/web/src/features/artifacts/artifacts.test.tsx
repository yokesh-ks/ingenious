import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Artifact } from "@/protocol";
import { FakeSocket } from "@/test/fake-socket";
import { renderApp } from "@/test/render-app";
import { threadsOf } from "./api";
import { visibleArtifacts } from "./artifacts-page";

const artifact = (fields: Partial<Artifact> = {}): Artifact => ({
  id: "a1",
  title: "Launch plan",
  version: 1,
  session_id: "s1",
  url: "/a/a1",
  kind: "doc",
  created_at: 1,
  updated_at: Date.now() - 60_000,
  opened_at: null,
  owned: true,
  shared: false,
  folder_id: null,
  ...fields,
});

const comment = (id: number, parent?: number) => ({
  id,
  author: "Ann",
  body: `c${id}`,
  created_at: id,
  resolved: false,
  by_owner: false,
  parent_id: parent,
});

describe("artifacts", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("filters, sorts and threads", () => {
    const list = [
      artifact(),
      artifact({
        id: "a2",
        title: "Budget",
        kind: "sheet",
        owned: false,
        folder_id: "f1",
        updated_at: 5,
      }),
    ];
    const base = {
      query: "",
      kind: "__all__",
      owner: "all" as const,
      folder: null,
      sort: "title" as const,
    };
    expect(visibleArtifacts(list, base).map((a) => a.id)).toEqual(["a2", "a1"]);
    expect(visibleArtifacts(list, { ...base, owner: "mine" }).map((a) => a.id)).toEqual(["a1"]);
    expect(visibleArtifacts(list, { ...base, folder: "f1" }).map((a) => a.id)).toEqual(["a2"]);
    expect(visibleArtifacts(list, { ...base, query: "laun" }).map((a) => a.id)).toEqual(["a1"]);
    expect(
      threadsOf([comment(1), comment(2, 1), comment(3)]).map((th) => [
        th.first.id,
        th.replies.map((r) => r.id),
      ]),
    ).toEqual([
      [1, [2]],
      [3, []],
    ]);
  });

  it("opens an artifact in a sandboxed preview", async () => {
    renderApp("/artifacts", {
      "GET /api/artifacts": () => [artifact()],
      "GET /api/artifact-folders": () => [],
    });
    await userEvent.click(await screen.findByRole("button", { name: "Preview Launch plan" }));
    const dialog = await screen.findByRole("dialog");
    const frame = within(dialog).getByTitle("Launch plan");
    expect(frame).toHaveAttribute("sandbox", "allow-scripts");
    expect(frame).toHaveAttribute("src", "http://host.test/a/a1");
  });

  it("makes folders and moves artifacts into them", async () => {
    let folders: Array<{ id: string; name: string; created_at: number; updated_at: number }> = [];
    let current = artifact();
    const { host } = renderApp("/artifacts", {
      "GET /api/artifacts": () => [current],
      "GET /api/artifact-folders": () => folders,
      "POST /api/artifact-folders": ({ body }) => {
        folders = [
          { id: "f1", name: (body as { name: string }).name, created_at: 1, updated_at: 1 },
        ];
        return folders[0];
      },
      "PUT /api/artifacts/a1/folder": ({ body }) =>
        (current = artifact({ folder_id: (body as { folder_id: string }).folder_id })),
    });
    await screen.findByRole("list", { name: "Your Artifacts" });
    await userEvent.click(screen.getByRole("button", { name: "New folder" }));
    await userEvent.type(screen.getByRole("textbox", { name: "Folder name" }), "Q1");
    await userEvent.click(screen.getByRole("button", { name: "Create" }));
    expect(await screen.findByRole("button", { name: "Q1" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Move Launch plan to a folder" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: "Q1" }));
    await waitFor(() =>
      expect(host.calls.find((c) => c.path === "/api/artifacts/a1/folder")?.body).toEqual({
        folder_id: "f1",
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Q1" }));
    expect(await screen.findByText("Launch plan")).toBeInTheDocument();
  });

  it("creates, copies and revokes a share link", async () => {
    let share: { token: string; role: string; created_at: number } | null = null;
    const { host, platform } = renderApp("/artifacts", {
      "GET /api/artifacts": () => [artifact()],
      "GET /api/artifact-folders": () => [],
      "GET /api/artifacts/a1/share": () => share,
      "POST /api/artifacts/a1/share": ({ body }) =>
        (share = { token: "tok", role: (body as { role: string }).role, created_at: 1 }),
      "DELETE /api/artifacts/a1/share": () => {
        share = null;
      },
    });
    await userEvent.click(await screen.findByRole("button", { name: "Share Launch plan" }));
    await userEvent.click(await screen.findByRole("button", { name: "Create link" }));
    const link = await screen.findByRole("textbox", { name: "Share link" });
    expect((link as HTMLInputElement).value).toMatch(/\/shared\/a\/tok$/);
    await userEvent.click(screen.getByRole("button", { name: "Copy link" }));
    expect(platform.calls.find((c) => c[0] === "copyText")?.[1]).toMatch(/\/shared\/a\/tok$/);
    await userEvent.click(screen.getByRole("button", { name: "Revoke link" }));
    await waitFor(() =>
      expect(
        host.calls.some((c) => c.method === "DELETE" && c.path === "/api/artifacts/a1/share"),
      ).toBe(true),
    );
  });

  it("shows comments and adds one", async () => {
    const { host } = renderApp("/artifacts", {
      "GET /api/artifacts": () => [artifact()],
      "GET /api/artifact-folders": () => [],
      "GET /api/artifacts/a1/comments": () => [
        {
          id: 1,
          author: "Ann",
          body: "Tighten the intro",
          created_at: Date.now(),
          resolved: false,
          by_owner: false,
        },
      ],
      "POST /api/artifacts/a1/comments": () => ({ id: 2 }),
      "POST /api/artifacts/a1/comments/1/resolve": () => ({ id: 1 }),
    });
    await userEvent.click(await screen.findByRole("button", { name: "Comments Launch plan" }));
    const sheet = await screen.findByRole("dialog");
    expect(await within(sheet).findByText("Tighten the intro")).toBeInTheDocument();
    await userEvent.click(within(sheet).getByRole("button", { name: "Resolve" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.path === "/api/artifacts/a1/comments/1/resolve")?.body,
      ).toEqual({ resolved: true }),
    );
    await userEvent.type(
      within(sheet).getByRole("textbox", { name: "New comment" }),
      "Done @agent",
    );
    await userEvent.click(within(sheet).getByRole("button", { name: "Add comment" }));
    await waitFor(() =>
      expect(
        host.calls.find((c) => c.path === "/api/artifacts/a1/comments" && c.method === "POST")
          ?.body,
      ).toEqual({
        body: "Done @agent",
        parent_id: null,
      }),
    );
  });

  it("starts a new artifact from a template and opens its chat", async () => {
    const { host, router } = renderApp("/artifacts", {
      "GET /api/artifacts": () => [],
      "GET /api/artifact-folders": () => [],
      "POST /api/artifacts/from-template": () => ({ artifact: artifact(), session: { id: "s7" } }),
    });
    await userEvent.click(await screen.findByRole("button", { name: "New" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: "Slides" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByRole("textbox", { name: "Title" })).toHaveValue("Untitled deck");
    await userEvent.click(within(dialog).getByRole("button", { name: "Create and open chat" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/chats/s7"));
    expect(host.calls.find((c) => c.path === "/api/artifacts/from-template")?.body).toMatchObject({
      kind: "slides",
      title: "Untitled deck",
    });
  });
});

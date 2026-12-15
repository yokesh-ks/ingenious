import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import { ApiRequestError, api } from "../client";

afterEach(() => vi.unstubAllGlobals());

const project = {
  id: "p1",
  name: "ingenious",
  path: "/code/ingenious",
  last_opened_at: 1,
  missing: false,
};

describe("api client", () => {
  it("lists recent projects", async () => {
    fakeFetch({ "GET /api/projects": [project] });
    await expect(api.recentProjects()).resolves.toEqual([project]);
  });

  it("posts the folder path to open a project", async () => {
    const fetch = fakeFetch({ "POST /api/projects": project });
    await api.openProject("/code/ingenious");
    const [, init] = fetch.mock.calls[0];
    expect(init?.method).toBe("POST");
    expect(JSON.parse(String(init?.body))).toEqual({ path: "/code/ingenious" });
  });

  it("lists a project's sessions", async () => {
    const fetch = fakeFetch({ "GET /api/projects/p1/sessions": [] });
    await expect(api.listSessions("p1")).resolves.toEqual([]);
    expect(String(fetch.mock.calls[0][0])).toBe("/api/projects/p1/sessions");
  });

  it("reads a chat's folder through its session's routes", async () => {
    const fetch = fakeFetch({
      "GET /api/sessions/c1/file": { path: "a.md", content: "" },
      "GET /api/sessions/c1/files": { files: [], truncated: false },
    });
    await api.projectFile({ session: "c1" }, "a.md");
    await api.projectFiles({ session: "c1" });
    expect(String(fetch.mock.calls[0][0])).toBe("/api/sessions/c1/file?path=a.md");
    expect(String(fetch.mock.calls[1][0])).toBe("/api/sessions/c1/files");
    expect(api.rawFileUrl({ session: "c 1" }, "x.png")).toBe(
      "/api/sessions/c%201/file/raw?path=x.png",
    );
  });

  it("loads the model catalog", async () => {
    const fetch = fakeFetch({ "GET /api/models": { providers: [], efforts: [], default: null } });
    await api.modelCatalog();
    expect(String(fetch.mock.calls[0][0])).toBe("/api/models");
  });

  it("creates a session with the chosen model, or none for the default", async () => {
    const fetch = fakeFetch({ "POST /api/projects/p1/sessions": {} });
    const model = { provider: "anthropic", model: "claude-opus-5-5", effort: "low" } as const;
    await api.createSession("p1", model);
    expect(JSON.parse(String(fetch.mock.calls[0][1]?.body))).toEqual({ model });
    await api.createSession("p1");
    expect(JSON.parse(String(fetch.mock.calls[1][1]?.body))).toEqual({});
    await api.createSession("p1", undefined, { worktree: true });
    expect(JSON.parse(String(fetch.mock.calls[2][1]?.body))).toEqual({ worktree: true });
  });

  it("reads a session's own git status through its session's route", async () => {
    const fetch = fakeFetch({
      "GET /api/sessions/s1/git/status": { branch: "x", detached: false, staged: 0, changed: 0 },
    });
    await api.gitStatus({ session: "s1" });
    expect(String(fetch.mock.calls[0][0])).toBe("/api/sessions/s1/git/status");
  });

  it("sets a session's approval mode", async () => {
    const fetch = fakeFetch({ "PUT /api/sessions/s%201/approval-mode": {} });
    await api.setApprovalMode("s 1", "full_auto");
    const [url, init] = fetch.mock.calls[0];
    expect(String(url)).toBe("/api/sessions/s%201/approval-mode");
    expect(init?.method).toBe("PUT");
    expect(JSON.parse(String(init?.body))).toEqual({ mode: "full_auto" });
  });

  it("lists a project's files and reads one by path", async () => {
    const fetch = fakeFetch({
      "GET /api/projects/p1/files": { files: [], truncated: false },
      "GET /api/projects/p1/file": { path: "a b.txt", content: "" },
    });
    await api.projectFiles("p1");
    await api.projectFile("p1", "a b.txt");
    expect(String(fetch.mock.calls[0][0])).toBe("/api/projects/p1/files");
    expect(String(fetch.mock.calls[1][0])).toBe("/api/projects/p1/file?path=a+b.txt");
  });

  it("renames, opens and deletes a project by its encoded id", async () => {
    const project = { id: "a b", name: "n", path: "/p", last_opened_at: 1, missing: false };
    const fetch = fakeFetch({
      "PATCH /api/projects/a%20b": project,
      "POST /api/projects/a%20b/open-in": project,
      "DELETE /api/projects/a%20b": project,
    });
    await api.renameProject("a b", "n");
    await api.openProjectIn("a b", "vs_code");
    await api.deleteProject("a b");
    expect(fetch.mock.calls.map(([url, init]) => `${init?.method} ${url}`)).toEqual([
      "PATCH /api/projects/a%20b",
      "POST /api/projects/a%20b/open-in",
      "DELETE /api/projects/a%20b",
    ]);
  });

  it("updates and forks a session by its encoded id", async () => {
    const fetch = fakeFetch({
      "PATCH /api/sessions/a%20b": { id: "a b" },
      "POST /api/sessions/a%20b/fork": { id: "c" },
    });
    await api.updateSession("a b", { pinned: true });
    expect(fetch.mock.calls[0][1]?.body).toBe(JSON.stringify({ pinned: true }));
    await expect(api.forkSession("a b")).resolves.toEqual({ id: "c" });
  });

  it("asks the server to show the folder dialog", async () => {
    const fetch = fakeFetch({ "POST /api/fs/pick-folder": { path: "/a b" } });
    await expect(api.pickFolder()).resolves.toEqual({ path: "/a b" });
    expect(String(fetch.mock.calls[0][0])).toBe("/api/fs/pick-folder");
  });

  it("throws the server's error message on failure", async () => {
    fakeFetch({
      "POST /api/projects": () => ({ status: 400, body: { error: "not a git repository" } }),
    });
    const failure = api.openProject("/tmp");
    await expect(failure).rejects.toBeInstanceOf(ApiRequestError);
    await expect(failure).rejects.toThrow("not a git repository");
  });

  it("reports an unreachable server", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => Promise.reject(new TypeError("Failed to fetch"))),
    );
    await expect(api.recentProjects()).rejects.toThrow(/cannot reach the ingenious server/i);
  });
});

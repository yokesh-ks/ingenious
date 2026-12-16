import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import ProjectRemoteForm from "../../components/ProjectRemoteForm";

afterEach(() => vi.unstubAllGlobals());

const remote = { target: "me@build-box", server_port: 3000, path: "/srv/app" };

describe("ProjectRemoteForm", () => {
  it("points a project at another machine", async () => {
    const fetch = fakeFetch({
      "GET /api/projects/p1/remote": null,
      "PUT /api/projects/p1/remote": remote,
    });
    render(<ProjectRemoteForm projectId="p1" projectName="app" />);

    expect(await screen.findByText(/New sessions run on this machine/)).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText("Machine"), "me@build-box");
    await userEvent.type(screen.getByLabelText("Project folder on that machine"), "/srv/app");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByText(/New sessions run on me@build-box/)).toBeInTheDocument();
    const put = fetch.mock.calls.find(([, init]) => init?.method === "PUT");
    expect(JSON.parse(String(put?.[1]?.body))).toEqual(remote);
  });

  it("reports a machine that cannot be reached", async () => {
    fakeFetch({
      "GET /api/projects/p1/remote": remote,
      "POST /api/projects/p1/remote/check": {
        reachable: false,
        error: "no Ingenious server answers at http://127.0.0.1:4100",
      },
    });
    render(<ProjectRemoteForm projectId="p1" projectName="app" />);

    await userEvent.click(await screen.findByRole("button", { name: "Test connection" }));

    expect(await screen.findByRole("status")).toHaveTextContent(
      "Cannot reach it: no Ingenious server answers",
    );
  });

  it("says when the machine answers, and runs the project here again", async () => {
    const fetch = fakeFetch({
      "GET /api/projects/p1/remote": remote,
      "POST /api/projects/p1/remote/check": { reachable: true, error: null },
      "DELETE /api/projects/p1/remote": () => ({ status: 200, body: null }),
    });
    render(<ProjectRemoteForm projectId="p1" projectName="app" />);

    await userEvent.click(await screen.findByRole("button", { name: "Test connection" }));
    expect(await screen.findByRole("status")).toHaveTextContent("me@build-box answers.");

    await userEvent.click(screen.getByRole("button", { name: "Run here instead" }));
    expect(await screen.findByText(/New sessions run on this machine/)).toBeInTheDocument();
    expect(fetch.mock.calls.some(([, init]) => init?.method === "DELETE")).toBe(true);
  });

  it("shows the server's reason when saving is refused", async () => {
    fakeFetch({
      "GET /api/projects/p1/remote": null,
      "PUT /api/projects/p1/remote": () => ({
        status: 400,
        body: { error: "the machine's name cannot start with '-'" },
      }),
    });
    render(<ProjectRemoteForm projectId="p1" projectName="app" />);

    await userEvent.type(await screen.findByLabelText("Machine"), "-oProxy");
    await userEvent.type(screen.getByLabelText("Project folder on that machine"), "/srv");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("cannot start with '-'");
  });
});

import { createMemoryHistory, RouterProvider } from "@tanstack/react-router";
import { render, screen } from "@testing-library/react";
import { HostProvider, LiveProvider } from "@/host";
import { makeRouter } from "@/router";
import { fakeHost } from "@/test/fake-host";

async function open(path: string) {
  const router = makeRouter(createMemoryHistory({ initialEntries: [path] }));
  render(
    <HostProvider client={fakeHost().client()}>
      <LiveProvider>
        <RouterProvider router={router} />
      </LiveProvider>
    </HostProvider>,
  );
  await router.load();
  return router;
}

// Every route the Dioxus app has (apps/ui/app/src/app.rs), with the title it shows.
const pages: Array<[string, string]> = [
  ["/", "Get ready for your first task"],
  ["/work", "Work"],
  ["/work/views/v1", "Views"],
  ["/work/timesheet", "Timesheet"],
  ["/work/trash", "Trash"],
  ["/chat", "Chat"],
  ["/chats/s1", "New chat"],
  ["/chat/discover", "Discover"],
  ["/chat/scratchpads", "Scratchpads"],
  ["/repositories/r1", "Workbench"],
  ["/repositories/r1/sessions/s1", "New chat"],
  ["/scheduled", "Scheduled"],
  ["/bots", "Bots"],
  ["/bots/b1", "Bots"],
  ["/bot-channels", "Channels"],
  ["/bot-channels/c1", "Channels"],
  ["/bot-gateways", "Messaging gateways"],
  ["/playbooks", "Playbooks"],
  ["/artifacts", "Your Artifacts"],
  ["/reviewer", "Reviewer"],
  ["/security", "Security"],
  ["/security/scans", "Security"],
  ["/usage", "Usage"],
  ["/settings", "Settings"],
  ["/settings/models", "Settings"],
  ["/pair", "Pair this browser"],
  ["/gallery", "Gallery"],
  ["/gallery/button", "Button"],
];

describe("routes", () => {
  it.each(pages)("%s opens %s", async (path, title) => {
    await open(path);
    expect(await screen.findByRole("heading", { name: title })).toBeInTheDocument();
  });

  it("opens a scratchpad and the shared pages by their address", async () => {
    await open("/chat/scratchpads/p1");
    expect(await screen.findByRole("alert")).toHaveTextContent("not found");
  });

  it.each(["/shared/t1", "/shared/a/t1"])("opens %s without pairing", async (path) => {
    await open(path);
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "This link does not exist or was revoked.",
    );
  });

  it("passes params to the page", async () => {
    await open("/security/scans");
    expect(await screen.findByRole("heading", { level: 2, name: "Scans" })).toBeInTheDocument();
  });

  it("redirects old project links", async () => {
    const router = await open("/projects/r1/sessions/s1");
    expect(router.state.location.pathname).toBe("/repositories/r1/sessions/s1");
  });

  it("shows a not-found page for unknown addresses", async () => {
    await open("/no/such/page");
    expect(
      await screen.findByRole("heading", { name: "This page does not exist" }),
    ).toBeInTheDocument();
  });
});

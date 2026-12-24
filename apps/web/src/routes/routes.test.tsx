import { createMemoryHistory, RouterProvider } from "@tanstack/react-router";
import { render, screen } from "@testing-library/react";
import { HostProvider } from "@/host";
import { makeRouter } from "@/router";
import { fakeHost } from "@/test/fake-host";

async function open(path: string) {
  const router = makeRouter(createMemoryHistory({ initialEntries: [path] }));
  render(
    <HostProvider client={fakeHost().client()}>
      <RouterProvider router={router} />
    </HostProvider>,
  );
  await router.load();
  return router;
}

// Every route the Dioxus app has (apps/ui/app/src/app.rs), with the title it shows.
const pages: Array<[string, string]> = [
  ["/", "Home"],
  ["/work", "Work"],
  ["/work/views/v1", "Work view"],
  ["/work/timesheet", "Work"],
  ["/chat", "Chat"],
  ["/chats/s1", "Chat"],
  ["/chat/discover", "Discover"],
  ["/chat/scratchpads", "Scratchpads"],
  ["/chat/scratchpads/p1", "Scratchpad"],
  ["/repositories/r1", "Repository"],
  ["/repositories/r1/sessions/s1", "Session"],
  ["/scheduled", "Scheduled"],
  ["/bots", "Bots"],
  ["/bots/b1", "Bot"],
  ["/bot-channels", "Bot channels"],
  ["/bot-channels/c1", "Bot channel"],
  ["/bot-gateways", "Bot gateways"],
  ["/playbooks", "Playbooks"],
  ["/artifacts", "Artifacts"],
  ["/reviewer", "Reviewer"],
  ["/security", "Security"],
  ["/security/scans", "Security"],
  ["/usage", "Usage"],
  ["/settings", "Settings"],
  ["/settings/models", "Settings"],
  ["/shared/t1", "Shared session"],
  ["/shared/a/t1", "Shared artifact"],
  ["/pair?code=ABC123", "Pair this device"],
  ["/gallery", "Gallery"],
  ["/gallery/button", "Gallery"],
];

describe("routes", () => {
  it.each(pages)("%s opens %s", async (path, title) => {
    await open(path);
    expect(await screen.findByRole("heading", { name: title })).toBeInTheDocument();
  });

  it("passes params to the page", async () => {
    await open("/repositories/r1/sessions/s9");
    expect(await screen.findByText("s9")).toBeInTheDocument();
  });

  it("keeps the pairing code from the search", async () => {
    await open("/pair?code=ABC123");
    expect(await screen.findByText("ABC123")).toBeInTheDocument();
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

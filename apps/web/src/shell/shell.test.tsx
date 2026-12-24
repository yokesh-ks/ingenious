import { createMemoryHistory, RouterProvider } from "@tanstack/react-router";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HostProvider } from "@/host";
import { makeRouter } from "@/router";
import { fakeHost } from "@/test/fake-host";
import { tick } from "./pomodoro";
import { resetShellPrefs } from "./prefs";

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

describe("shell", () => {
  beforeEach(() => {
    localStorage.clear();
    resetShellPrefs();
    Object.defineProperty(navigator, "platform", { value: "Linux x86_64", configurable: true });
  });

  it("shows exactly the nine SideRail features and marks the current one", async () => {
    await open("/bots/b1");
    const rail = await screen.findByRole("navigation", { name: "Sections" });
    const links = within(rail).getAllByRole("link").slice(1); // the first is the home mark
    expect(links.map((l) => l.textContent)).toEqual([
      "Chat",
      "Work",
      "Bots",
      "Scheduled",
      "Artifacts",
      "Reviewer",
      "Security",
      "Usage",
      "Settings",
    ]);
    expect(within(rail).getByRole("link", { name: "Bots" })).toHaveAttribute(
      "aria-current",
      "page",
    );
  });

  it("hides the rail in Focus Mode", async () => {
    await open("/chat");
    await screen.findByRole("navigation", { name: "Sections" });
    await userEvent.click(screen.getByRole("button", { name: "Turn on Focus Mode" }));
    expect(screen.queryByRole("navigation", { name: "Sections" })).not.toBeInTheDocument();
    expect(screen.getByRole("timer", { name: "Pomodoro timer" })).toBeInTheDocument();
  });

  it("opens the palette with its shortcut and goes where it is told", async () => {
    const router = await open("/chat");
    await screen.findByRole("navigation", { name: "Sections" });
    await userEvent.keyboard("{Control>}k{/Control}");
    await userEvent.click(await screen.findByRole("option", { name: "Open Usage" }));
    expect(router.state.location.pathname).toBe("/usage");
  });

  it("collapses the rail to icons", async () => {
    await open("/chat");
    await userEvent.click(
      await screen.findByRole("button", { name: "Show only icons in the side rail" }),
    );
    expect(screen.getByRole("button", { name: "Show names in the side rail" })).toBeInTheDocument();
  });
});

describe("Pomodoro", () => {
  it("counts down and swaps work and break", () => {
    expect(tick({ phase: "work", left: 10 }, 25, 5)).toEqual({ phase: "work", left: 9 });
    expect(tick({ phase: "work", left: 1 }, 25, 5)).toEqual({ phase: "break", left: 300 });
    expect(tick({ phase: "break", left: 1 }, 25, 5)).toEqual({ phase: "work", left: 1500 });
  });
});

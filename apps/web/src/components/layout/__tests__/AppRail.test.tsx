import { cleanup, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import AppRail from "../AppRail";

function railLinks(path: string) {
  cleanup();
  render(<AppRail path={path} />);
  return within(screen.getByRole("navigation", { name: "Sections" })).getAllByRole("link");
}

describe("AppRail", () => {
  it("lists the nine SideRail features in PRD order with their destinations", () => {
    const links = railLinks("/");
    expect(links.map((link) => [link.textContent, link.getAttribute("href")])).toEqual([
      ["Chat", "/chat"],
      ["Work", "/work"],
      ["Bots", "/bots"],
      ["Scheduled", "/scheduled"],
      ["Artifacts", "/artifacts"],
      ["Reviewer", "/reviewer"],
      ["Security", "/security"],
      ["Usage", "/usage"],
      ["Settings", "/settings"],
    ]);
  });

  it.each([
    ["/", "Work"],
    ["/work", "Work"],
    ["/projects/p1", "Work"],
    ["/projects/p1/sessions/s1", "Work"],
    ["/chat", "Chat"],
    ["/chats/c1", "Chat"],
    ["/bots", "Bots"],
    ["/usage", "Usage"],
    ["/settings", "Settings"],
    ["/settings/general", "Settings"],
    ["/scheduled", "Scheduled"],
  ])("marks only the active feature at %s", (path, label) => {
    const current = railLinks(path).filter((link) => link.hasAttribute("aria-current"));
    expect(current.map((link) => link.textContent)).toEqual([label]);
  });

  it.each(["/nowhere", "/projects", "/plugins"])(
    "marks no feature at %s, which has no page",
    (path) => {
      expect(railLinks(path).some((link) => link.hasAttribute("aria-current"))).toBe(false);
    },
  );

  it("keeps every feature reachable from the keyboard", () => {
    for (const link of railLinks("/")) {
      expect(link.tabIndex).toBe(0);
      expect(link.className).toContain("focus-visible:ring-2");
    }
  });
});

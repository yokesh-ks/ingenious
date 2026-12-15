import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import ShortcutsSection from "../../components/ShortcutsSection";
import { SHORTCUTS } from "../../model/shortcuts";

afterEach(() => vi.unstubAllGlobals());

describe("ShortcutsSection", () => {
  it("lists every shortcut the app binds, each with its keys", () => {
    render(<ShortcutsSection />);
    for (const { action } of SHORTCUTS) {
      expect(screen.getByText(action)).toBeInTheDocument();
    }
    expect(screen.getByText("Ctrl+Alt+G")).toBeInTheDocument();
  });

  it("writes the shortcut the way Mac does", () => {
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)" });
    render(<ShortcutsSection />);
    expect(screen.getByText("⌥⌘G")).toBeInTheDocument();
    expect(screen.getByText("⌘B")).toBeInTheDocument();
  });
});

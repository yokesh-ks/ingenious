import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import NotificationsSection from "../../components/NotificationsSection";

const STORAGE_KEY = "ingenious-notifications-enabled";

beforeEach(() => localStorage.clear());
afterEach(() => localStorage.clear());

describe("NotificationsSection", () => {
  it("shows the toggle on by default", () => {
    render(<NotificationsSection />);
    const toggle = screen.getByRole("switch", { name: /disable notifications/i });
    expect(toggle).toHaveAttribute("aria-checked", "true");
  });

  it("turns notifications off when clicked and persists to localStorage", async () => {
    render(<NotificationsSection />);
    const toggle = screen.getByRole("switch");
    await userEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(localStorage.getItem(STORAGE_KEY)).toBe("false");
  });

  it("turns notifications back on without a reload", async () => {
    localStorage.setItem(STORAGE_KEY, "false");
    render(<NotificationsSection />);
    const toggle = screen.getByRole("switch", { name: /enable notifications/i });
    expect(toggle).toHaveAttribute("aria-checked", "false");
    await userEvent.click(toggle);
    expect(toggle).toHaveAttribute("aria-checked", "true");
    expect(localStorage.getItem(STORAGE_KEY)).toBe("true");
  });

  it("restores off state from localStorage on mount", () => {
    localStorage.setItem(STORAGE_KEY, "false");
    render(<NotificationsSection />);
    expect(screen.getByRole("switch")).toHaveAttribute("aria-checked", "false");
  });
});

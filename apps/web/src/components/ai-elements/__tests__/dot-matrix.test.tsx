import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DotMatrix, type DotMatrixState, dotMatrixFrames, dotMatrixStates } from "../dot-matrix";

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function litCells(container: HTMLElement) {
  return container.querySelectorAll("circle[data-lit]").length;
}

describe("DotMatrix", () => {
  it("has twenty states, each with its own pattern of 5×5 frames", () => {
    expect(dotMatrixStates).toHaveLength(20);
    const seen = new Set<string>();
    for (const state of dotMatrixStates) {
      const frames = dotMatrixFrames(state);
      expect(frames.length).toBeGreaterThan(0);
      for (const frame of frames) {
        expect(frame).toHaveLength(5);
        for (const row of frame) expect(row).toMatch(/^[#.]{5}$/);
      }
      seen.add(JSON.stringify(frames));
    }
    expect(seen.size).toBe(20);
  });

  it("announces its label in a status region and hides the dots", () => {
    const { container } = render(<DotMatrix state="thinking" label="Agent is thinking" />);
    const status = screen.getByRole("status");
    expect(status).toHaveAccessibleName("Agent is thinking");
    expect(container.querySelector("svg")).toHaveAttribute("aria-hidden", "true");
    expect(container.querySelectorAll("circle")).toHaveLength(25);
  });

  it("falls back to the state name as its label", () => {
    render(<DotMatrix state="offline" />);
    expect(screen.getByRole("status")).toHaveAccessibleName("offline");
  });

  it("steps through its frames over time", () => {
    vi.useFakeTimers();
    const { container } = render(<DotMatrix state="connecting" />);
    expect(litCells(container)).toBe(1);
    act(() => vi.advanceTimersByTime(260));
    expect(litCells(container)).toBe(4);
  });

  it("shows a static first frame when the user prefers reduced motion", () => {
    vi.useFakeTimers();
    vi.spyOn(window, "matchMedia").mockImplementation(
      (query: string) =>
        ({
          matches: query.includes("reduce"),
          media: query,
          addEventListener() {},
          removeEventListener() {},
        }) as unknown as MediaQueryList,
    );
    const { container } = render(<DotMatrix state="connecting" />);
    act(() => vi.advanceTimersByTime(2000));
    expect(litCells(container)).toBe(1);
  });

  it("restarts from the first frame when the state changes", () => {
    vi.useFakeTimers();
    const { container, rerender } = render(<DotMatrix state="connecting" />);
    act(() => vi.advanceTimersByTime(260));
    rerender(<DotMatrix state={"idle" satisfies DotMatrixState} />);
    expect(litCells(container)).toBe(1);
  });

  it("inherits currentColor and lets outcome colours be overridden", () => {
    const { container, rerender } = render(<DotMatrix state="streaming" />);
    expect(screen.getByRole("status").getAttribute("style")).toBeNull();
    expect(container.querySelector("circle")).toHaveAttribute("fill", "currentColor");
    rerender(<DotMatrix state="success" />);
    expect(screen.getByRole("status").style.color).toBe("var(--dot-matrix-success, var(--proof))");
  });
});

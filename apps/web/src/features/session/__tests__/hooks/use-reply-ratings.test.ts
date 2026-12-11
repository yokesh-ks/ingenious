import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "@/api/client";
import { useReplyRatings } from "../../hooks/use-reply-ratings";

afterEach(() => vi.restoreAllMocks());

describe("useReplyRatings", () => {
  it("loads the stored ratings", async () => {
    vi.spyOn(api, "sessionRatings").mockResolvedValue([{ turn: 2, rating: "up" }]);
    const { result } = renderHook(() => useReplyRatings("s1"));
    await waitFor(() => expect(result.current.ratings).toEqual({ 2: "up" }));
  });

  it("rates, changes and clears a turn", async () => {
    vi.spyOn(api, "sessionRatings").mockResolvedValue([]);
    const set = vi.spyOn(api, "setRating").mockResolvedValue([]);
    const { result } = renderHook(() => useReplyRatings("s1"));
    act(() => result.current.rate(1, "up"));
    expect(result.current.ratings).toEqual({ 1: "up" });
    act(() => result.current.rate(1, "down"));
    expect(result.current.ratings).toEqual({ 1: "down" });
    act(() => result.current.rate(1, null));
    expect(result.current.ratings).toEqual({});
    expect(set).toHaveBeenLastCalledWith("s1", 1, null);
  });

  it("puts the old rating back when the server refuses", async () => {
    vi.spyOn(api, "sessionRatings").mockResolvedValue([{ turn: 1, rating: "up" }]);
    vi.spyOn(api, "setRating").mockRejectedValue(new Error("no"));
    const { result } = renderHook(() => useReplyRatings("s1"));
    await waitFor(() => expect(result.current.ratings).toEqual({ 1: "up" }));
    act(() => result.current.rate(1, "down"));
    await waitFor(() => expect(result.current.ratings).toEqual({ 1: "up" }));
  });
});

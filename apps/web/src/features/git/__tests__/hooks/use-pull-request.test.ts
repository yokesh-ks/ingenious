import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PullRequestState } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import { notifyPullRequestChanged, usePullRequest } from "../../hooks/use-pull-request";

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const pr = (state: PullRequestState) => ({
  number: 9,
  url: "https://github.com/acme/widgets/pull/9",
  title: "Add widgets",
  state,
});

describe("usePullRequest", () => {
  it("is null while no pull request was opened from the session", async () => {
    const fetch = fakeFetch({ "GET /api/sessions/s1/pull-request": null });
    const { result } = renderHook(() => usePullRequest("s1"));
    await waitFor(() => expect(fetch).toHaveBeenCalled());
    expect(result.current.pullRequest).toBeNull();
  });

  it("reads nothing for a chat", () => {
    const fetch = fakeFetch({});
    const { result } = renderHook(() => usePullRequest(null));
    expect(result.current.pullRequest).toBeNull();
    expect(fetch).not.toHaveBeenCalled();
  });

  it("updates the state while the page is open", async () => {
    let state: PullRequestState = "open";
    fakeFetch({ "GET /api/sessions/s1/pull-request": () => ({ body: pr(state) }) });
    const { result } = renderHook(() => usePullRequest("s1", { refreshMs: 20 }));
    await waitFor(() => expect(result.current.pullRequest?.state).toBe("open"));

    state = "merged";
    await waitFor(() => expect(result.current.pullRequest?.state).toBe("merged"));
  });

  it("reads again when the session opens one", async () => {
    let found: ReturnType<typeof pr> | null = null;
    const fetch = fakeFetch({ "GET /api/sessions/s1/pull-request": () => ({ body: found }) });
    const { result } = renderHook(() => usePullRequest("s1"));
    await waitFor(() => expect(fetch).toHaveBeenCalledTimes(1));

    found = pr("open");
    act(() => notifyPullRequestChanged("s2"));
    act(() => notifyPullRequestChanged("s1"));
    await waitFor(() => expect(result.current.pullRequest?.number).toBe(9));
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("keeps the last state and says why it could not be refreshed", async () => {
    let fail = false;
    fakeFetch({
      "GET /api/sessions/s1/pull-request": () =>
        fail ? { status: 502, body: { error: "cannot reach GitHub" } } : { body: pr("open") },
    });
    const { result } = renderHook(() => usePullRequest("s1"));
    await waitFor(() => expect(result.current.pullRequest?.state).toBe("open"));

    fail = true;
    act(() => result.current.reload());
    await waitFor(() => expect(result.current.error).toBe("cannot reach GitHub"));
    expect(result.current.pullRequest?.state).toBe("open");
  });
});

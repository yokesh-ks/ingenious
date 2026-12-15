import { renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import { useProjectAgents } from "../../hooks/use-project-agents";

const found = {
  agents: [
    {
      name: "reviewer",
      description: "Reviews changes",
      tools: ["read", "grep"],
      path: ".agents/agents/reviewer.md",
    },
  ],
  problems: [],
};

describe("useProjectAgents", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("reads the project's agents when it opens", async () => {
    fakeFetch({ "GET /api/projects/p1/agents": found });
    const { result } = renderHook(() => useProjectAgents("p1"));
    await waitFor(() => expect(result.current).toEqual(found));
  });

  it("has none for a chat", () => {
    const fetch = fakeFetch({});
    const { result } = renderHook(() => useProjectAgents(null));
    expect(result.current).toBeNull();
    expect(fetch).not.toHaveBeenCalled();
  });
});

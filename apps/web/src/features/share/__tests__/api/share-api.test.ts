import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeFetch } from "@/test/fake-fetch";
import { sharedSource, shareUrl } from "../../api/share-api";

afterEach(() => vi.unstubAllGlobals());

describe("sharedSource", () => {
  it("reads the link's own socket, never the session's", () => {
    const source = sharedSource("tok");
    expect(source.socketUrl({ protocol: "http:", host: "box:3000" })).toBe(
      "ws://box:3000/api/shared/tok/ws",
    );
    expect(source.socketUrl({ protocol: "https:", host: "box" })).toBe(
      "wss://box/api/shared/tok/ws",
    );
    expect(source.changes).toBeUndefined();
  });

  it("pages the link's events", async () => {
    const fetch = fakeFetch({ "GET /api/shared/tok/events": [] });
    const source = sharedSource("tok");
    await source.eventsPage({ before: 9, limit: 50 });
    await source.events(4);
    expect(String(fetch.mock.calls[0][0])).toBe("/api/shared/tok/events?before=9&limit=50");
    expect(String(fetch.mock.calls[1][0])).toBe("/api/shared/tok/events?after=4");
  });
});

describe("shareUrl", () => {
  it("is the page a teammate opens", () => {
    expect(shareUrl("http://box:3000", "tok")).toBe("http://box:3000/shared/tok");
  });
});

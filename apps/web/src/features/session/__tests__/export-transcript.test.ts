import { afterEach, describe, expect, it, vi } from "vitest";
import type { SessionTranscript } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import { exportTranscript, transcriptFileName } from "../export-transcript";

const transcript: SessionTranscript = {
  session_id: "s1",
  project_id: "p1",
  title: "Fix the login bug!",
  exported_at: 1,
  running: true,
  events: [
    {
      seq: 1,
      ts: 1,
      type: "user_message",
      session_id: "s1",
      text: "list files",
      source: "human",
    },
    {
      seq: 2,
      ts: 2,
      type: "tool_call",
      session_id: "s1",
      call_id: "c1",
      name: "bash",
      args: { command: "ls" },
      turn: 1,
      step: 1,
    },
  ],
};

/** Stubs the download: returns the saved blobs and the names they got. */
function captureDownloads() {
  const blobs: Blob[] = [];
  const names: string[] = [];
  // jsdom has no object URLs.
  Object.assign(URL, {
    createObjectURL: vi.fn((blob: Blob) => {
      blobs.push(blob);
      return "blob:transcript";
    }),
    revokeObjectURL: vi.fn(),
  });
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
    this: HTMLAnchorElement,
  ) {
    names.push(this.download);
  });
  return { blobs, names };
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("transcriptFileName", () => {
  it("names the file after the session", () => {
    expect(transcriptFileName(transcript)).toBe("fix-the-login-bug-transcript.json");
  });

  it("falls back to a plain name for a title with no letters", () => {
    expect(transcriptFileName({ ...transcript, title: "!!!" })).toBe("session-transcript.json");
  });
});

describe("exportTranscript", () => {
  it("saves the server's transcript as a JSON file", async () => {
    fakeFetch({ "GET /api/sessions/s1/transcript": transcript });
    const { blobs, names } = captureDownloads();

    await exportTranscript("s1");

    expect(names).toEqual(["fix-the-login-bug-transcript.json"]);
    expect(blobs[0].type).toBe("application/json");
    expect(JSON.parse(await blobs[0].text())).toEqual(transcript);
  });

  it("fails without saving when the server refuses", async () => {
    fakeFetch({
      "GET /api/sessions/s1/transcript": () => ({
        status: 404,
        body: { error: "session not found" },
      }),
    });
    const { names } = captureDownloads();

    await expect(exportTranscript("s1")).rejects.toThrow(/session not found/);
    expect(names).toEqual([]);
  });
});

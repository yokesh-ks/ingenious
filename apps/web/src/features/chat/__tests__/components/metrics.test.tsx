import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { SessionStats } from "@/api/types";
import { fakeFetch } from "@/test/fake-fetch";
import ReplyFooter from "../../components/ReplyFooter";
import SessionMetrics from "../../components/SessionMetrics";

const stats: SessionStats = {
  turns: 1,
  steps: 6,
  usage_steps: 6,
  usage: { input: 80_000, output: 3_400, cache_read: 160_000, cache_write: 10_000 },
  model_ms: 40_000,
  tool_ms: 2_000,
  ttft_ms: 3_000,
  ttft_steps: 6,
  decode_ms: 20_000,
  decode_tokens: 3_220,
  last_context_tokens: 10_240,
  context_window: 128_000,
  estimated_cost: 420_000,
};

describe("SessionMetrics", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("reads turns, steps, speed, tokens, cache hit and context use", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": stats });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    const bar = await screen.findByRole("group", { name: "Session metrics" });
    expect(bar).toHaveTextContent("1 turns 6 steps · 161 tok/s");
    expect(bar).not.toHaveTextContent("Context limit unknown");
    expect(bar).toHaveTextContent("253K tok · Cache hit 64%");
    expect(screen.getByLabelText("8% of context used")).toBeInTheDocument();
  });

  it("leaves out what it cannot know", async () => {
    fakeFetch({
      "GET /api/sessions/s1/stats": {
        ...stats,
        decode_ms: 0,
        decode_tokens: 0,
        context_window: null,
      },
    });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    const bar = await screen.findByRole("group", { name: "Session metrics" });
    expect(bar).not.toHaveTextContent("tok/s");
    expect(screen.queryByLabelText(/of context used/)).not.toBeInTheDocument();
    expect(bar).toHaveTextContent("Context limit unknown · no auto-compact");
  });

  it("labels the cost as an estimate", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": stats });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    const bar = await screen.findByRole("group", { name: "Session metrics" });
    expect(bar).toHaveTextContent("Est. cost $0.42");
  });

  it("shows tokens only when a price is unknown", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": { ...stats, estimated_cost: null } });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    const bar = await screen.findByRole("group", { name: "Session metrics" });
    expect(bar).toHaveTextContent("253K tok");
    expect(bar).not.toHaveTextContent(/cost|\$/);
  });

  it("shows each bucket of the usage on hover", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": stats });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    await userEvent.hover(await screen.findByText(/253K tok/));
    const tip = await screen.findByRole("tooltip");
    expect(tip).toHaveTextContent(/Input\s*80K/);
    expect(tip).toHaveTextContent(/Output\s*3.4K/);
    expect(tip).toHaveTextContent(/Cache read\s*160K/);
    expect(tip).toHaveTextContent(/Cache write\s*10K/);
    expect(tip).not.toHaveTextContent("not reported");
  });

  it("says which steps reported no usage", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": { ...stats, usage_steps: 4 } });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    await userEvent.hover(await screen.findByText(/253K tok/));
    expect(await screen.findByRole("tooltip")).toHaveTextContent(
      "Usage not reported for 2 of 6 steps",
    );
  });

  it("says when the provider reports no usage, rather than zero", async () => {
    fakeFetch({
      "GET /api/sessions/s1/stats": {
        ...stats,
        usage_steps: 0,
        usage: { input: 0, output: 0, cache_read: 0, cache_write: 0 },
        decode_ms: 0,
        decode_tokens: 0,
      },
    });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    const bar = await screen.findByRole("group", { name: "Session metrics" });
    expect(bar).toHaveTextContent("Usage not reported");
    expect(bar).not.toHaveTextContent(/\b0 tok/);
  });

  it("labels the cost as an estimate", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": stats });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    const bar = await screen.findByRole("group", { name: "Session metrics" });
    expect(bar).toHaveTextContent("Est. cost $0.42");
  });

  it("shows tokens only when a price is unknown", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": { ...stats, estimated_cost: null } });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    const bar = await screen.findByRole("group", { name: "Session metrics" });
    expect(bar).toHaveTextContent("253K tok");
    expect(bar).not.toHaveTextContent(/cost|\$/);
  });

  it("shows each bucket of the usage on hover", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": stats });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    await userEvent.hover(await screen.findByText(/253K tok/));
    const tip = await screen.findByRole("tooltip");
    expect(tip).toHaveTextContent(/Input\s*80K/);
    expect(tip).toHaveTextContent(/Output\s*3.4K/);
    expect(tip).toHaveTextContent(/Cache read\s*160K/);
    expect(tip).toHaveTextContent(/Cache write\s*10K/);
    expect(tip).not.toHaveTextContent("not reported");
  });

  it("says which steps reported no usage", async () => {
    fakeFetch({ "GET /api/sessions/s1/stats": { ...stats, usage_steps: 4 } });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    await userEvent.hover(await screen.findByText(/253K tok/));
    expect(await screen.findByRole("tooltip")).toHaveTextContent(
      "Usage not reported for 2 of 6 steps",
    );
  });

  it("says when the provider reports no usage, rather than zero", async () => {
    fakeFetch({
      "GET /api/sessions/s1/stats": {
        ...stats,
        usage_steps: 0,
        usage: { input: 0, output: 0, cache_read: 0, cache_write: 0 },
        decode_ms: 0,
        decode_tokens: 0,
      },
    });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    const bar = await screen.findByRole("group", { name: "Session metrics" });
    expect(bar).toHaveTextContent("Usage not reported");
    expect(bar).not.toHaveTextContent(/\b0 tok/);
  });

  it("shows nothing before the first step", async () => {
    const fetch = fakeFetch({ "GET /api/sessions/s1/stats": { ...stats, steps: 0 } });
    render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    await waitFor(() => expect(fetch).toHaveBeenCalled());
    expect(screen.queryByRole("group", { name: "Session metrics" })).not.toBeInTheDocument();
  });

  it("reloads when the session moves on", async () => {
    const fetch = fakeFetch({ "GET /api/sessions/s1/stats": stats });
    const { rerender } = render(<SessionMetrics sessionId="s1" refreshKey="a" />);
    await screen.findByRole("group", { name: "Session metrics" });
    rerender(<SessionMetrics sessionId="s1" refreshKey="b" />);
    await waitFor(() => expect(fetch).toHaveBeenCalledTimes(2));
  });
});

describe("ReplyFooter", () => {
  it("copies the reply and shows the turn's tokens and time", async () => {
    const writeText = vi.fn(async () => {});
    Object.assign(navigator, { clipboard: { writeText } });
    render(
      <ReplyFooter
        text="All done."
        usage={{ input: 50_000, output: 900, cache_read: 9_000, cache_write: 0 }}
        at={new Date().setHours(14, 34)}
      />,
    );
    expect(screen.getByText("Usage 59.9K tok")).toBeInTheDocument();
    expect(screen.getByText("14:34")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Copy reply" }));
    expect(writeText).toHaveBeenCalledWith("All done.");
  });

  it("explains the usage on hover", async () => {
    render(
      <ReplyFooter
        text="x"
        usage={{ input: 1_000, output: 200, cache_read: 3_000, cache_write: 40 }}
        at={null}
      />,
    );
    await userEvent.hover(screen.getByText("Usage 4.2K tok"));
    const tip = await screen.findByRole("tooltip");
    expect(tip).toHaveTextContent(/Input\s*1K/);
    expect(tip).toHaveTextContent(/Output\s*200/);
    expect(tip).toHaveTextContent(/Cache read\s*3K/);
    expect(tip).toHaveTextContent(/Cache write\s*40/);
  });

  it("shows only Copy without usage or time", () => {
    render(<ReplyFooter text="x" usage={null} at={null} />);
    expect(screen.getByRole("button", { name: "Copy reply" })).toBeInTheDocument();
    expect(screen.queryByText(/Usage/)).not.toBeInTheDocument();
  });

  it("shares the reply with the project and session named", async () => {
    const share = vi.fn(async () => {});
    Object.assign(navigator, { share });
    render(
      <ReplyFooter
        text="**Done**"
        usage={null}
        at={null}
        share={{ project: "demo", session: "Fix" }}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Share reply" }));
    expect(share).toHaveBeenCalledWith({
      title: "demo · Fix",
      text: "**Done**\n\n— demo · Fix",
    });
    Object.assign(navigator, { share: undefined });
  });

  it("copies the shared form when the browser has no share sheet", async () => {
    const writeText = vi.fn(async () => {});
    Object.assign(navigator, { share: undefined, clipboard: { writeText } });
    render(
      <ReplyFooter text="Hi" usage={null} at={null} share={{ project: "demo", session: "Fix" }} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Share reply" }));
    expect(writeText).toHaveBeenCalledWith("Hi\n\n— demo · Fix");
    expect(await screen.findByRole("button", { name: "Copied to share" })).toBeInTheDocument();
  });

  it("does nothing, without throwing, when there is no share sheet or clipboard", async () => {
    Object.assign(navigator, { share: undefined, clipboard: undefined });
    render(
      <ReplyFooter text="Hi" usage={null} at={null} share={{ project: "demo", session: "Fix" }} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Share reply" }));
    expect(screen.getByRole("button", { name: "Share reply" })).toBeInTheDocument();
  });

  it("has no share action without a source", () => {
    render(<ReplyFooter text="x" usage={null} at={null} />);
    expect(screen.queryByRole("button", { name: "Share reply" })).not.toBeInTheDocument();
  });
});

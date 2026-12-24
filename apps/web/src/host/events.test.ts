import { FakeSocket } from "@/test/fake-socket";
import { type Batch, EventSocket } from "./events";

const event = (seq: number, session = "s1") => ({
  seq,
  ts: 0,
  type: "output",
  session_id: session,
  call_id: "c",
  stream: "stdout",
  text: `line ${seq}`,
});

function start() {
  const live = new EventSocket({ url: "ws://h/ws", open: FakeSocket.open, backoff: () => 100 });
  const batches: Batch[] = [];
  live.onBatch((b) => batches.push(b));
  live.start();
  return { live, batches };
}

describe("EventSocket", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    FakeSocket.all = [];
  });
  afterEach(() => vi.useRealTimers());

  it("delivers messages in batches", () => {
    const { batches } = start();
    FakeSocket.latest().accept();
    for (let i = 1; i <= 50; i++) FakeSocket.latest().receive(event(i));
    vi.advanceTimersByTime(20);
    expect(batches).toHaveLength(1);
    expect(batches[0]?.messages).toHaveLength(50);
  });

  it("reconnects, re-sends subscriptions and queued messages, and marks the batch", () => {
    const { live, batches } = start();
    FakeSocket.latest().accept();
    live.subscribe("browser:s1", { type: "browser_attach", session_id: "s1" });
    FakeSocket.latest().drop();
    expect(live.status).toBe("offline");
    live.send({ type: "interrupt", session_id: "s1" });
    vi.advanceTimersByTime(100);
    const second = FakeSocket.latest();
    expect(FakeSocket.all).toHaveLength(2);
    second.accept();
    expect(live.status).toBe("online");
    expect(second.sent.map((s) => JSON.parse(s).type)).toEqual(["browser_attach", "interrupt"]);
    vi.advanceTimersByTime(20);
    expect(batches.at(-1)?.reconnected).toBe(true);
  });

  it("stops reconnecting once stopped", () => {
    const { live } = start();
    FakeSocket.latest().accept();
    live.stop();
    vi.advanceTimersByTime(1000);
    expect(FakeSocket.all).toHaveLength(1);
  });
});

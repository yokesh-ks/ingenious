import { render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import type { SessionEnvelope } from "@/protocol";
import { fakeHost } from "@/test/fake-host";
import { FakeSocket } from "@/test/fake-socket";
import { HostProvider } from "./context";
import { EventSocket } from "./events";
import { LiveProvider, useLink, useSessionEvents } from "./live";

const event = (seq: number) =>
  ({
    seq,
    ts: 0,
    type: "output",
    session_id: "s1",
    call_id: "c",
    stream: "stdout",
    text: `line ${seq}`,
  }) as unknown as SessionEnvelope;

function Transcript() {
  const [seqs, setSeqs] = useState<number[]>([]);
  const link = useLink();
  useSessionEvents(
    "s1",
    (events) => setSeqs((old) => [...old, ...events.map((e) => e.seq)]),
    () => seqs.at(-1) ?? 0,
  );
  return (
    <p>
      {link}: {seqs.join(",")}
    </p>
  );
}

describe("live session events", () => {
  beforeEach(() => {
    FakeSocket.all = [];
  });

  it("fetches the events missed while the socket was down", async () => {
    const host = fakeHost({
      "GET /api/sessions/s1/events": ({ url }) =>
        url.searchParams.get("after") === "2" ? [event(3), event(4)] : [],
    });
    const socket = new EventSocket({
      url: "ws://h/ws",
      open: FakeSocket.open,
      backoff: () => 0,
      batchMs: 0,
    });
    render(
      <HostProvider client={host.client()}>
        <LiveProvider socket={socket}>
          <Transcript />
        </LiveProvider>
      </HostProvider>,
    );
    await waitFor(() => expect(FakeSocket.all).toHaveLength(1));
    FakeSocket.latest().accept();
    FakeSocket.latest().receive(event(1));
    FakeSocket.latest().receive(event(2));
    expect(await screen.findByText("online: 1,2")).toBeInTheDocument();
    FakeSocket.latest().drop();
    await waitFor(() => expect(FakeSocket.all).toHaveLength(2));
    FakeSocket.latest().accept();
    expect(await screen.findByText("online: 1,2,3,4")).toBeInTheDocument();
  });
});

import { fakeHost, jsonError } from "@/test/fake-host";
import { HostError } from "./client";

describe("HostClient", () => {
  it("shakes hands and keeps the capabilities both sides know", async () => {
    const host = fakeHost();
    const agreed = await host.client().handshake();
    expect(agreed.version).toBe(1);
    expect([...agreed.capabilities].toSorted()).toEqual(["events", "inbox", "interface"]);
  });

  it("falls back to GET /api/protocol on an older host", async () => {
    const host = fakeHost({
      "POST /api/protocol/handshake": () => jsonError(404, "no"),
      "GET /api/protocol": () => ({ version: 1, min_version: 1, capabilities: ["events"] }),
    });
    const agreed = await host.client().handshake();
    expect([...agreed.capabilities]).toEqual(["events"]);
  });

  it("reports a version mismatch", async () => {
    const host = fakeHost({
      "POST /api/protocol/handshake": () => ({
        host: { version: 9, min_version: 8, capabilities: [] },
        granted: [],
        device_id: null,
      }),
    });
    await expect(host.client().handshake()).rejects.toMatchObject({
      kind: "mismatch",
      permanent: true,
    });
  });

  it("sends the device token and reads the host's error code", async () => {
    const host = fakeHost({
      "GET /api/sessions/s1": () => jsonError(404, "No such session", "session_not_found"),
    });
    const error = await host
      .client("t0k")
      .get("/api/sessions/s1")
      .catch((e: unknown) => e);
    expect(error).toBeInstanceOf(HostError);
    expect((error as HostError).code).toBe("session_not_found");
    expect((error as HostError).permanent).toBe(true);
    expect(host.calls[0]?.auth).toBe("Bearer t0k");
  });

  it("builds the socket address with the token", () => {
    expect(fakeHost().client("a b").socketUrl()).toBe("ws://host.test/ws?access_token=a+b");
  });
});

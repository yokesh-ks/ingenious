import { negotiate } from "./handshake";

describe("negotiate", () => {
  it("uses the newest version both sides speak and drops unknown capabilities", () => {
    const result = negotiate(
      { version: 3, min_version: 1, capabilities: ["events", "teleport"] },
      [],
      {
        version: 2,
        min: 1,
      },
    );
    expect(result.ok && result.value.version).toBe(2);
    expect(result.ok && [...result.value.capabilities]).toEqual(["events"]);
  });

  it("says when the host is too new", () => {
    const result = negotiate({ version: 5, min_version: 4, capabilities: [] }, [], {
      version: 2,
      min: 1,
    });
    expect(result).toEqual({
      ok: false,
      mismatch: { kind: "host-too-new", hostMin: 4, uiVersion: 2 },
    });
  });

  it("says when the host is too old", () => {
    const result = negotiate({ version: 1, min_version: 1, capabilities: [] }, [], {
      version: 3,
      min: 2,
    });
    expect(result).toEqual({
      ok: false,
      mismatch: { kind: "host-too-old", hostVersion: 1, uiMin: 2 },
    });
  });
});

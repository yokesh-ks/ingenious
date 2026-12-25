import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { hostErrorKey, hostErrorText } from "./errors";

const server = path.resolve(import.meta.dirname, "../../../../server");

/** Every code the host sends with `.code("…")`, read from its sources. */
function sentCodes(dir: string, out = new Set<string>()): Set<string> {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== "target") sentCodes(full, out);
    } else if (entry.name.endsWith(".rs")) {
      for (const m of readFileSync(full, "utf8").matchAll(/\.code\("([a-z0-9_]+)"/g))
        out.add(m[1] as string);
    }
  }
  return out;
}

describe("host errors", () => {
  it("shows the catalogue's text for a known code, with the host's values", () => {
    expect(hostErrorKey("session_not_found")).toBe("hostError.sessionNotFound");
    expect(hostErrorText({ error: "no such session", code: "session_not_found" }, 404)).not.toBe(
      "no such session",
    );
  });

  it("falls back to the host's English, then to the status", () => {
    expect(hostErrorText({ error: "Disk full", code: "never_sent" }, 500)).toBe("Disk full");
    expect(hostErrorText(undefined, 502)).toBe("Request failed (502)");
  });

  it("has a translation for every code the host sends", () => {
    const codes = [...sentCodes(server)];
    expect(codes.length).toBeGreaterThan(20);
    expect(codes.filter((code) => hostErrorKey(code) === null)).toEqual([]);
  });
});

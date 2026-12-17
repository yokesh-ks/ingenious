import "./english.js";
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  check,
  claim,
  deviceName,
  isThisComputer,
  originPattern,
  parsePairing,
  revoke,
  storedPairing,
  type Pairing,
} from "../src/lib/pairing.js";
import { fakeFetch } from "./fake.js";

const pairing: Pairing = { host: "http://127.0.0.1:3000", deviceId: "d1", token: "t1", pairedAt: 5 };

test("a pairing link gives its host and code", () => {
  assert.deepEqual(parsePairing(" http://192.168.1.20:3000/pair?code=AB12-CD34 "), {
    host: "http://192.168.1.20:3000",
    code: "AB12-CD34",
  });
});

test("a code alone goes to the host on this computer", () => {
  assert.deepEqual(parsePairing("AB12CD34"), { host: "http://127.0.0.1:3000", code: "AB12CD34" });
});

test("anything else is explained, not sent", () => {
  for (const input of ["", "   ", "not a code!", "ftp://host/pair?code=x", "http://host:3000/pair"]) {
    assert.ok("error" in parsePairing(input), input);
  }
});

test("only this computer needs no extra permission", () => {
  assert.equal(isThisComputer("http://127.0.0.1:3000"), true);
  assert.equal(isThisComputer("http://localhost:4000"), true);
  assert.equal(isThisComputer("http://192.168.1.20:3000"), false);
  assert.equal(originPattern("http://192.168.1.20:3000"), "http://192.168.1.20/*");
});

test("a claim sends the code, a name and the extension's kind, and keeps the token", async () => {
  const host = fakeFetch(() => ({ status: 200, body: { device_id: "d1", token: "t1" } }));
  const result = await claim(host.fetch, "http://127.0.0.1:3000", "AB12", "Chrome on macOS", 5);
  assert.deepEqual(result, { ok: true, pairing });
  assert.equal(host.sent[0]!.url, "http://127.0.0.1:3000/api/pairing/claim");
  assert.deepEqual(host.sent[0]!.body, { code: "AB12", name: "Chrome on macOS", platform: "extension" });
});

test("a wrong code, a refusal or a host that's down is explained", async () => {
  const wrong = await claim(fakeFetch(() => ({ status: 403 })).fetch, "http://h:1", "x", "n", 0);
  assert.deepEqual(wrong, {
    ok: false,
    error: "That code is wrong or has expired. Refresh it in Settings → Pairing and try again.",
  });
  const refused = await claim(fakeFetch(() => ({ status: 500 })).fetch, "http://h:1", "x", "n", 0);
  assert.equal(refused.ok, false);
  const down = await claim(fakeFetch(() => "down").fetch, "http://h:1", "x", "n", 0);
  assert.deepEqual(down, { ok: false, error: "Can't reach Ingenious at http://h:1. Check that it's running." });
});

test("a check shakes hands with the token and reads what was granted", async () => {
  const host = fakeFetch(() => ({ status: 200, body: { device_id: "d1", granted: ["chat"], host: {} } }));
  assert.deepEqual(await check(host.fetch, pairing), { kind: "paired", pairing, granted: ["chat"] });
  const sent = host.sent[0]!;
  assert.equal(sent.url, "http://127.0.0.1:3000/api/protocol/handshake");
  assert.equal(sent.headers.authorization, "Bearer t1");
  assert.deepEqual(sent.body, { version: 1, min_version: 1, capabilities: [], requested: ["chat"] });
});

test("a revoked token shows as revoked, from this computer or another", async () => {
  // This computer: the host answers, but for no device.
  const here = fakeFetch(() => ({ status: 200, body: { device_id: null, granted: ["chat"] } }));
  assert.deepEqual(await check(here.fetch, pairing), { kind: "revoked", host: pairing.host });
  // Another computer: the host refuses the token.
  const there = fakeFetch(() => ({ status: 401 }));
  assert.deepEqual(await check(there.fetch, pairing), { kind: "revoked", host: pairing.host });
});

test("a host that's down or too old is unreachable, and the pairing is kept", async () => {
  assert.deepEqual(await check(fakeFetch(() => "down").fetch, pairing), { kind: "unreachable", pairing });
  assert.deepEqual(await check(fakeFetch(() => ({ status: 404 })).fetch, pairing), { kind: "unreachable", pairing });
});

test("unpairing asks the host to revoke the device", async () => {
  const host = fakeFetch(() => ({ status: 200 }));
  assert.equal(await revoke(host.fetch, pairing), true);
  assert.equal(host.sent[0]!.url, "http://127.0.0.1:3000/api/devices/d1/revoke");
  assert.equal(host.sent[0]!.headers.authorization, "Bearer t1");
  assert.equal(await revoke(fakeFetch(() => ({ status: 403 })).fetch, pairing), false);
  assert.equal(await revoke(fakeFetch(() => "down").fetch, pairing), false);
});

test("a stored pairing is read back only when it's whole", () => {
  assert.deepEqual(storedPairing({ ...pairing }), pairing);
  assert.equal(storedPairing({ host: "h", token: "t" }), undefined);
  assert.equal(storedPairing("t1"), undefined);
});

test("the host lists the browser by its system", () => {
  assert.equal(deviceName("macOS"), "Chrome on macOS");
  assert.equal(deviceName(undefined), "Chrome extension");
});

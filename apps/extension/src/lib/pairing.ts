// Pairing with the host (docs/pairing.md, #580): the user pastes the link
// or code from Settings → Pairing, the extension claims it and keeps the
// device token, and every later check shakes hands with that token so a
// revoked token is noticed.

export const DEFAULT_HOST = "http://127.0.0.1:3000";
export const PLATFORM = "extension";
const PROTOCOL_VERSION = 1;
/** The remote capabilities the extension asks for. */
export const REQUESTED = ["chat"] as const;

export interface Pairing {
  host: string;
  deviceId: string;
  token: string;
  pairedAt: number;
}

export type Parsed = { host: string; code: string } | { error: string };

/**
 * Reads what the user pasted: the pairing link, `http://host/pair?code=…`,
 * or the code alone, which goes to the host on this computer.
 */
export function parsePairing(input: string, fallbackHost: string = DEFAULT_HOST): Parsed {
  const text = input.trim();
  if (text === "") return { error: "Paste the pairing link or code from Settings → Pairing." };
  if (!/^[a-z][a-z0-9+.-]*:\/\//i.test(text)) {
    if (!/^[A-Za-z0-9-]+$/.test(text)) return { error: "That isn't a pairing link or code." };
    return { host: fallbackHost, code: text };
  }
  let url: URL;
  try {
    url = new URL(text);
  } catch {
    return { error: "That isn't a pairing link or code." };
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") {
    return { error: "The pairing link must start with http:// or https://." };
  }
  const code = url.searchParams.get("code")?.trim();
  if (!code) return { error: "The pairing link has no code in it." };
  return { host: url.origin, code };
}

/** The host permission Chrome needs before the extension may reach `host`. */
export function originPattern(host: string): string {
  const url = new URL(host);
  return `${url.protocol}//${url.hostname}/*`;
}

/** Whether `host` is this computer, which the manifest already allows. */
export function isThisComputer(host: string): boolean {
  const name = new URL(host).hostname;
  return name === "127.0.0.1" || name === "localhost";
}

export type Fetch = (url: string, init: RequestInit) => Promise<Response>;

export type ClaimResult = { ok: true; pairing: Pairing } | { ok: false; error: string };

export async function claim(
  fetcher: Fetch,
  host: string,
  code: string,
  name: string,
  now: number,
): Promise<ClaimResult> {
  let response: Response;
  try {
    response = await fetcher(`${host}/api/pairing/claim`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ code, name, platform: PLATFORM }),
    });
  } catch {
    return { ok: false, error: `Can't reach Ingenious at ${host}. Check that it's running.` };
  }
  if (response.status === 403) {
    return { ok: false, error: "That code is wrong or has expired. Refresh it in Settings → Pairing and try again." };
  }
  if (!response.ok) {
    return { ok: false, error: `Ingenious at ${host} refused the pairing (${response.status}).` };
  }
  const body = (await response.json().catch(() => null)) as { device_id?: unknown; token?: unknown } | null;
  if (typeof body?.device_id !== "string" || typeof body.token !== "string") {
    return { ok: false, error: `Ingenious at ${host} sent an answer the extension doesn't understand.` };
  }
  return { ok: true, pairing: { host, deviceId: body.device_id, token: body.token, pairedAt: now } };
}

export type Link =
  | { kind: "unpaired" }
  | { kind: "checking"; pairing: Pairing }
  | { kind: "paired"; pairing: Pairing; granted: string[] }
  | { kind: "unreachable"; pairing: Pairing }
  | { kind: "revoked"; host: string };

/**
 * Shakes hands with the host using the stored token. The host answers 401
 * from another computer, and no device from this one, once the device is
 * revoked.
 */
export async function check(fetcher: Fetch, pairing: Pairing): Promise<Link> {
  let response: Response;
  try {
    response = await fetcher(`${pairing.host}/api/protocol/handshake`, {
      method: "POST",
      headers: { "content-type": "application/json", authorization: `Bearer ${pairing.token}` },
      body: JSON.stringify({
        version: PROTOCOL_VERSION,
        min_version: PROTOCOL_VERSION,
        capabilities: [],
        requested: REQUESTED,
      }),
    });
  } catch {
    return { kind: "unreachable", pairing };
  }
  if (response.status === 401) return { kind: "revoked", host: pairing.host };
  if (!response.ok) return { kind: "unreachable", pairing };
  const reply = (await response.json().catch(() => null)) as { device_id?: unknown; granted?: unknown } | null;
  if (reply === null) return { kind: "unreachable", pairing };
  if (reply.device_id !== pairing.deviceId) return { kind: "revoked", host: pairing.host };
  const granted = Array.isArray(reply.granted) ? reply.granted.filter((g): g is string => typeof g === "string") : [];
  return { kind: "paired", pairing, granted };
}

/** Reads a stored pairing back, or nothing when it isn't one. */
export function storedPairing(value: unknown): Pairing | undefined {
  if (typeof value !== "object" || value === null) return undefined;
  const v = value as Record<string, unknown>;
  if (
    typeof v.host === "string" &&
    typeof v.deviceId === "string" &&
    typeof v.token === "string" &&
    typeof v.pairedAt === "number"
  ) {
    return { host: v.host, deviceId: v.deviceId, token: v.token, pairedAt: v.pairedAt };
  }
  return undefined;
}

/** The name the host lists the extension under. */
export function deviceName(platform: string | undefined): string {
  return platform ? `Chrome on ${platform}` : "Chrome extension";
}

/**
 * Asks the host to revoke this browser. Only the host's own computer may
 * revoke a device, so from another computer this fails and the user
 * revokes it in Settings → Pairing; the extension forgets it either way.
 */
export async function revoke(fetcher: Fetch, pairing: Pairing): Promise<boolean> {
  try {
    const response = await fetcher(
      `${pairing.host}/api/devices/${encodeURIComponent(pairing.deviceId)}/revoke`,
      { method: "POST", headers: { authorization: `Bearer ${pairing.token}` } },
    );
    return response.ok;
  } catch {
    return false;
  }
}

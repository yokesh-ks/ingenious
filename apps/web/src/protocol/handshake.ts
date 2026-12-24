// The versioned handshake between the app and the host (PRD §5.1). These
// few types live in apps/ui/crates/protocol until #773 moves that crate
// into server/; everything else comes from ./generated/api-types.ts.
import type { RemoteCapability } from "./generated/api-types";

/** The protocol version this build speaks. */
export const PROTOCOL_VERSION = 1;
/** The oldest protocol version this build still speaks. */
export const MIN_PROTOCOL_VERSION = 1;

export const PROTOCOL_PATH = "/api/protocol";
export const HANDSHAKE_PATH = "/api/protocol/handshake";
export const HIGHLIGHT_PATH = "/api/highlight";
export const SOCKET_PATH = "/ws";

/** Protocol features. Unknown names from a newer host are ignored. */
export const KNOWN_CAPABILITIES = [
  "events",
  "event_paging",
  "browser_frames",
  "inbox",
  "schedules",
  "interface",
  "highlight",
] as const;
export type ProtocolCapability = (typeof KNOWN_CAPABILITIES)[number];

/** What a host says about itself at PROTOCOL_PATH. */
export type HostInfo = { version: number; min_version: number; capabilities: string[] };

/** What the app sends to HANDSHAKE_PATH; the device token goes in the header. */
export type Handshake = {
  version: number;
  min_version: number;
  capabilities: string[];
  requested: RemoteCapability[];
};

/** The host's answer to a handshake. */
export type HandshakeReply = {
  host: HostInfo;
  granted: RemoteCapability[];
  device_id: string | null;
};

/** What both sides settled on. */
export type Negotiated = {
  version: number;
  capabilities: ReadonlySet<ProtocolCapability>;
  granted: ReadonlySet<RemoteCapability>;
};

export type Mismatch =
  | { kind: "host-too-new"; hostMin: number; uiVersion: number }
  | { kind: "host-too-old"; hostVersion: number; uiMin: number };

/** Settles the version and capabilities to use with `host`, or says why not. */
export function negotiate(
  host: HostInfo,
  granted: RemoteCapability[] = [],
  ui: { version: number; min: number } = { version: PROTOCOL_VERSION, min: MIN_PROTOCOL_VERSION },
): { ok: true; value: Negotiated } | { ok: false; mismatch: Mismatch } {
  if (host.min_version > ui.version) {
    return {
      ok: false,
      mismatch: { kind: "host-too-new", hostMin: host.min_version, uiVersion: ui.version },
    };
  }
  if (host.version < ui.min) {
    return {
      ok: false,
      mismatch: { kind: "host-too-old", hostVersion: host.version, uiMin: ui.min },
    };
  }
  const known = new Set<string>(KNOWN_CAPABILITIES);
  const capabilities = new Set(
    host.capabilities.filter((c): c is ProtocolCapability => known.has(c)),
  );
  return {
    ok: true,
    value: { version: Math.min(host.version, ui.version), capabilities, granted: new Set(granted) },
  };
}

import {
  type ApiError,
  HANDSHAKE_PATH,
  type Handshake,
  type HandshakeReply,
  type HostInfo,
  KNOWN_CAPABILITIES,
  MIN_PROTOCOL_VERSION,
  type Mismatch,
  type Negotiated,
  negotiate,
  PROTOCOL_PATH,
  PROTOCOL_VERSION,
  type RemoteCapability,
} from "@/protocol";
import { t } from "@/i18n";
import { hostErrorText } from "./errors";

const ALL_REMOTE: RemoteCapability[] = [
  "chat",
  "workbench_view",
  "workbench_control",
  "terminal",
  "file_operations",
  "bot_approvals",
  "usage",
];

/** Why a host call failed. */
export class HostError extends Error {
  constructor(
    readonly kind: "status" | "network" | "mismatch",
    message: string,
    readonly status?: number,
    readonly body?: ApiError,
    readonly mismatch?: Mismatch,
  ) {
    super(message);
    this.name = "HostError";
  }

  /** The host's stable error code, such as `session_not_found`. */
  get code(): string | undefined {
    return this.body?.code ?? undefined;
  }

  /** True for answers a retry cannot change (4xx and version mismatches). */
  get permanent(): boolean {
    return this.kind === "mismatch" || (this.status !== undefined && this.status < 500);
  }
}

export type HostClientOptions = {
  /** Where the host is; empty means the origin that served the app. */
  base?: string;
  /** A paired device's token, sent as `Authorization: Bearer`. */
  token?: string | null;
  fetch?: typeof fetch;
};

/** One host: typed JSON calls and the protocol handshake. */
export class HostClient {
  readonly base: string;
  readonly token: string | null;
  private readonly doFetch: typeof fetch;

  constructor(options: HostClientOptions = {}) {
    this.base = (options.base ?? "").replace(/\/$/, "");
    this.token = options.token ?? null;
    this.doFetch = options.fetch ?? ((...args) => fetch(...args));
  }

  /** The same host and transport with another device token. */
  withToken(token: string | null): HostClient {
    return new HostClient({ base: this.base, token, fetch: this.doFetch });
  }

  /** The event socket's address, with the device token when there is one. */
  socketUrl(path = "/ws"): string {
    const origin = this.base || window.location.origin;
    const url = new URL(path, origin.replace(/^http/, "ws"));
    if (this.token) url.searchParams.set("access_token", this.token);
    return url.toString();
  }

  /** Fetches a file (an export or a download) with the device token. */
  async download(path: string): Promise<Blob> {
    const headers: Record<string, string> = {};
    if (this.token) headers.Authorization = `Bearer ${this.token}`;
    const reply = await this.doFetch(`${this.base}${path}`, { headers });
    if (!reply.ok) throw new Error(`${reply.status} ${reply.statusText}`);
    return reply.blob();
  }

  async request<T>(method: string, path: string, body?: unknown): Promise<T> {
    const headers: Record<string, string> = { Accept: "application/json" };
    if (this.token) headers.Authorization = `Bearer ${this.token}`;
    let payload: BodyInit | undefined;
    if (body instanceof Blob || body instanceof ArrayBuffer) {
      payload = body;
      headers["Content-Type"] = "application/octet-stream";
    } else if (body !== undefined) {
      payload = JSON.stringify(body);
      headers["Content-Type"] = "application/json";
    }
    let response: Response;
    try {
      response = await this.doFetch(`${this.base}${path}`, { method, headers, body: payload });
    } catch {
      throw new HostError("network", t("api.cannotReachServer"));
    }
    if (!response.ok) {
      let apiError: ApiError | undefined;
      try {
        apiError = (await response.json()) as ApiError;
      } catch {
        apiError = undefined;
      }
      throw new HostError(
        "status",
        hostErrorText(apiError, response.status),
        response.status,
        apiError,
      );
    }
    if (response.status === 204) return undefined as T;
    const text = await response.text();
    return (text ? JSON.parse(text) : undefined) as T;
  }

  get<T>(path: string): Promise<T> {
    return this.request<T>("GET", path);
  }
  post<T>(path: string, body?: unknown): Promise<T> {
    return this.request<T>("POST", path, body);
  }
  put<T>(path: string, body?: unknown): Promise<T> {
    return this.request<T>("PUT", path, body);
  }
  patch<T>(path: string, body?: unknown): Promise<T> {
    return this.request<T>("PATCH", path, body);
  }
  delete<T = void>(path: string): Promise<T> {
    return this.request<T>("DELETE", path);
  }

  /**
   * Shakes hands with the host and settles the version, capabilities and
   * granted remote capabilities. An older host serves only PROTOCOL_PATH.
   */
  async handshake(): Promise<Negotiated> {
    const hello: Handshake = {
      version: PROTOCOL_VERSION,
      min_version: MIN_PROTOCOL_VERSION,
      capabilities: [...KNOWN_CAPABILITIES],
      requested: ALL_REMOTE,
    };
    let info: HostInfo;
    let granted: RemoteCapability[] = [];
    try {
      const reply = await this.post<HandshakeReply>(HANDSHAKE_PATH, hello);
      info = reply.host;
      granted = reply.granted;
    } catch (error) {
      if (error instanceof HostError && (error.status === 404 || error.status === 405)) {
        info = await this.get<HostInfo>(PROTOCOL_PATH);
      } else {
        throw error;
      }
    }
    const result = negotiate(info, granted);
    if (!result.ok) {
      throw new HostError(
        "mismatch",
        mismatchMessage(result.mismatch),
        undefined,
        undefined,
        result.mismatch,
      );
    }
    return result.value;
  }
}

function mismatchMessage(m: Mismatch): string {
  return m.kind === "host-too-new"
    ? `The host needs protocol version ${m.hostMin} or newer, and this app speaks ${m.uiVersion}.`
    : `The host speaks protocol version ${m.hostVersion}, and this app needs ${m.uiMin} or newer.`;
}

const TOKEN_KEY = "ingenious.pairingToken";
const HOST_KEY = "ingenious.host";

function tokenKey(base: string): string {
  return base ? `${TOKEN_KEY}@${base}` : TOKEN_KEY;
}

/** This browser's paired device token for a host ("" is the host that served the app). */
export function storedToken(base = ""): string | null {
  try {
    return localStorage.getItem(tokenKey(base));
  } catch {
    return null;
  }
}

export function storeToken(token: string | null, base = ""): void {
  try {
    if (token) localStorage.setItem(tokenKey(base), token);
    else localStorage.removeItem(tokenKey(base));
  } catch {
    // Storage can be off; the token then lasts for this visit only.
  }
}

/** The host this app talks to: "" is the host that served it, otherwise a URL. */
export function storedHost(): string {
  try {
    return localStorage.getItem(HOST_KEY) ?? "";
  } catch {
    return "";
  }
}

export function storeHost(base: string): void {
  try {
    if (base) localStorage.setItem(HOST_KEY, base);
    else localStorage.removeItem(HOST_KEY);
  } catch {
    // Storage can be off; the choice then lasts for this visit only.
  }
}

/** A host address as typed: trims it, adds http:// when no scheme is given, drops a trailing slash. */
export function normaliseHost(input: string): string | null {
  const text = input.trim();
  if (!text) return "";
  try {
    const url = new URL(/^[a-z]+:\/\//i.test(text) ? text : `http://${text}`);
    if (url.protocol !== "http:" && url.protocol !== "https:") return null;
    return url.origin;
  } catch {
    return null;
  }
}

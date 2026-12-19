// The side panel's pairing state, kept apart from the page so it can be
// tested without Chrome.

import {
  check,
  claim,
  deviceName,
  isThisComputer,
  originPattern,
  parsePairing,
  revoke,
  type Fetch,
  type Link,
} from "./pairing.js";
import { forgetPairing, loadPairing, savePairing, type Storage } from "./store.js";
import { t } from "./i18n.js";

export interface Deps {
  storage: Storage;
  fetch: Fetch;
  /** Asks Chrome for a host permission; must run inside the click. */
  requestOrigin(pattern: string): Promise<boolean>;
  now(): number;
  /** The operating system, for the name the host lists. */
  platform?: string;
}

export interface View {
  link: Link;
  error?: string;
  busy: boolean;
}

export class PanelState {
  view: View = { link: { kind: "unpaired" }, busy: false };

  constructor(
    private readonly deps: Deps,
    private readonly render: (view: View) => void,
  ) {}

  private set(view: Partial<View>): void {
    this.view = { ...this.view, ...view };
    this.render(this.view);
  }

  /** Loads the stored pairing and checks it with the host. */
  async refresh(): Promise<void> {
    const pairing = await loadPairing(this.deps.storage);
    if (!pairing) {
      if (this.view.link.kind !== "revoked") this.set({ link: { kind: "unpaired" } });
      return;
    }
    const current = this.view.link;
    const known = "pairing" in current && current.pairing.token === pairing.token;
    if (!known) this.set({ link: { kind: "checking", pairing } });
    const link = await check(this.deps.fetch, pairing);
    if (link.kind === "revoked") await forgetPairing(this.deps.storage);
    this.set({ link });
  }

  /** Pairs with what the user pasted. */
  async pair(input: string): Promise<void> {
    const parsed = parsePairing(input);
    if ("error" in parsed) {
      this.set({ error: parsed.error });
      return;
    }
    this.set({ busy: true, error: undefined });
    // Chrome asks the user here, so this must be the first thing awaited.
    const allowed = isThisComputer(parsed.host) || (await this.deps.requestOrigin(originPattern(parsed.host)));
    if (!allowed) {
      this.set({ busy: false, error: t("extension.pair.needPermission", { host: parsed.host }) });
      return;
    }
    const result = await claim(this.deps.fetch, parsed.host, parsed.code, deviceName(this.deps.platform), this.deps.now());
    if (!result.ok) {
      this.set({ busy: false, error: result.error });
      return;
    }
    await savePairing(this.deps.storage, result.pairing);
    this.set({ busy: false, link: { kind: "checking", pairing: result.pairing } });
    await this.refresh();
  }

  /** Revokes this browser on the host where it can, and forgets the host. */
  async unpair(): Promise<void> {
    const pairing = await loadPairing(this.deps.storage);
    this.set({ busy: true });
    if (pairing) await revoke(this.deps.fetch, pairing);
    await forgetPairing(this.deps.storage);
    this.set({ busy: false, error: undefined, link: { kind: "unpaired" } });
  }
}

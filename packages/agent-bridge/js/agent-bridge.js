// The <ingenious-agent> WebComponent (#658): a live agent chat from an
// Ingenious host, drawn by agent-ui compiled to WASM. Works in any page or
// framework (React, Vue, Svelte, plain HTML).
//
//   <script type="module" src="./agent-bridge.js"></script>
//   <ingenious-agent host="http://127.0.0.1:3001" session="…"></ingenious-agent>
//
// Attributes: host, session, lang (BCP 47), theme (light or dark). Set a
// pairing token as the `token` property rather than an attribute, so it
// stays out of the page's markup.
import init, { mountAgent } from "./agent_bridge.js";

let loading;

/** Loads the WASM once; pass its URL when it is not beside this file. */
export function load(wasm) {
  loading ??= init(wasm ? { module_or_path: wasm } : undefined);
  return loading;
}

class IngeniousAgent extends HTMLElement {
  async connectedCallback() {
    if (this.mounted) return;
    this.mounted = true;
    await load();
    const root = document.createElement("div");
    this.replaceChildren(root);
    const attr = (name) => this.getAttribute(name) ?? undefined;
    mountAgent(
      root,
      attr("host"),
      attr("session"),
      this.token ?? attr("token"),
      attr("lang") ?? (document.documentElement.lang || undefined),
      attr("theme"),
    );
  }
}

if (!customElements.get("ingenious-agent")) {
  customElements.define("ingenious-agent", IngeniousAgent);
}

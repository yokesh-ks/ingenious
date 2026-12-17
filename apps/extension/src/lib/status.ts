// What the side panel says about its link to the host.

import type { Link } from "./pairing.js";

export interface StatusText {
  title: string;
  detail: string;
}

export function statusText(link: Link): StatusText {
  switch (link.kind) {
    case "unpaired":
      return {
        title: "Not paired yet",
        detail: "Open Settings → Pairing in Ingenious, then paste its link or code here.",
      };
    case "checking":
      return { title: "Checking…", detail: `Reaching Ingenious at ${link.pairing.host}.` };
    case "paired":
      return {
        title: "Paired",
        detail:
          link.granted.includes("chat")
            ? `Connected to Ingenious at ${link.pairing.host}.`
            : `Connected to Ingenious at ${link.pairing.host}. To chat from here, turn on Chat for this browser in Settings → Remote Control.`,
      };
    case "unreachable":
      return {
        title: "Can't reach Ingenious",
        detail: `Ingenious at ${link.pairing.host} isn't answering. Check that it's running.`,
      };
    case "revoked":
      return {
        title: "Unpaired on the host",
        detail: `Ingenious at ${link.host} revoked this browser. Pair again to reconnect.`,
      };
  }
}

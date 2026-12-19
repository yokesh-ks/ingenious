// What the side panel says about its link to the host.

import { t } from "./i18n.js";
import type { Link } from "./pairing.js";

export interface StatusText {
  title: string;
  detail: string;
}

export function statusText(link: Link): StatusText {
  switch (link.kind) {
    case "unpaired":
      return { title: t("extension.status.unpairedTitle"), detail: t("extension.status.unpairedDetail") };
    case "checking":
      return {
        title: t("extension.status.checkingTitle"),
        detail: t("extension.status.checkingDetail", { host: link.pairing.host }),
      };
    case "paired":
      return {
        title: t("extension.status.pairedTitle"),
        detail: link.granted.includes("chat")
          ? t("extension.status.pairedDetail", { host: link.pairing.host })
          : t("extension.status.pairedNoChat", { host: link.pairing.host }),
      };
    case "unreachable":
      return {
        title: t("extension.status.unreachableTitle"),
        detail: t("extension.status.unreachableDetail", { host: link.pairing.host }),
      };
    case "revoked":
      return {
        title: t("extension.status.revokedTitle"),
        detail: t("extension.status.revokedDetail", { host: link.host }),
      };
  }
}

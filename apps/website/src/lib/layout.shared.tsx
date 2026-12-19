// Shared Fumadocs layout options for /docs (ADR 0034). The mark is the
// same one SiteHeader.astro uses, so the docs nav matches the rest of
// the site.
import type { BaseLayoutProps } from "fumadocs-ui/layouts/shared";
import mark from "../../../../docs/design/assets/Logos/clan-mark.svg?url";
import markReversed from "../../../../docs/design/assets/Logos/clan-mark-reversed.svg?url";

export function baseOptions(): BaseLayoutProps & { tabMode?: "top" | "auto" } {
  return {
    nav: {
      title: (
        <>
          <picture>
            <source srcSet={markReversed} media="(prefers-color-scheme: dark)" />
            <img src={mark} alt="" width="20" height="20" />
          </picture>
          Ingenious
        </>
      ),
      url: `${import.meta.env.BASE_URL.replace(/\/$/, "")}/`,
    },
    // Guide/Reference as a visible top tab bar, not the sidebar dropdown.
    tabMode: "top",
  };
}

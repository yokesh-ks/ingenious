import { Link } from "@tanstack/react-router";
import { type ReactNode, useState } from "react";
import { Input } from "@/components/ui/input";
import { t } from "@/i18n";
import { cn } from "@/lib/utils";
import { Config as ReviewerConfig } from "../reviewer/config";
import { CapsForm } from "../usage/budget";
import { useBudget } from "../usage/api";
import { ConnectedApps } from "./apps";
import { ArchivedSessions } from "./archived";
import { Appearance, GitHub, GitLab, Notifications, Server, Shortcuts } from "./basics";
import { BackupExport, Diagnostics } from "./data";
import { Defaults } from "./defaults";
import { Extensions, McpServers, Plugins } from "./extensions";
import { DEFAULT_SETTINGS, findPages, settingsPage } from "./pages";
import { Reading } from "./parts";
import { Projects } from "./projects";
import { ProviderKeys } from "./providers";
import { LocalApi, Pairing, RemoteControl } from "./remote";
import { RulesMemory } from "./rules";
import { Skills } from "./skills";
import { Search, Voice, WebFetch, Widgets } from "./tools";

function UsageCaps() {
  const { status } = useBudget();
  if (!status.data) return <Reading text={t("common.loading")} />;
  return (
    <div className="flex flex-col gap-2">
      <h3 className="font-medium">{t("settings.usage.capsTitle")}</h3>
      <p className="text-sm text-ink-muted">{t("settings.usage.capsAbout")}</p>
      <CapsForm caps={status.data.caps} />
    </div>
  );
}

function NotBuiltYet({ coming }: { coming: string }) {
  return (
    <section className="flex flex-col gap-2 rounded-lg border border-dashed border-line-strong p-6">
      <p className="text-sm">{coming}</p>
      <p className="text-xs text-ink-muted">{t("settings.coming.notYet")}</p>
    </section>
  );
}

/** Each built page's body, by address; the rest say what they will hold. */
export const BODIES: Record<string, () => ReactNode> = {
  appearance: () => <Appearance />,
  notifications: () => <Notifications />,
  shortcuts: () => <Shortcuts />,
  providers: () => <ProviderKeys />,
  skills: () => <Skills />,
  projects: () => <Projects />,
  server: () => <Server />,
  reviewer: () => <ReviewerConfig />,
  voice: () => <Voice />,
  github: () => <GitHub />,
  gitlab: () => <GitLab />,
  usage: () => <UsageCaps />,
  defaults: () => <Defaults />,
  archived: () => <ArchivedSessions />,
  webfetch: () => <WebFetch />,
  search: () => <Search />,
  widgets: () => <Widgets />,
  "rules-memory": () => <RulesMemory />,
  mcp: () => <McpServers />,
  plugins: () => <Plugins />,
  extensions: () => <Extensions />,
  pairing: () => <Pairing />,
  "remote-control": () => <RemoteControl />,
  "local-api": () => <LocalApi />,
  "backup-export": () => <BackupExport />,
  diagnostics: () => <Diagnostics />,
  "connected-apps": () => <ConnectedApps />,
};

/** Settings: a searchable list of pages beside the one open. */
export function SettingsPage({ section }: { section?: string }) {
  const slug = section ?? DEFAULT_SETTINGS;
  const page = settingsPage(slug);
  const [query, setQuery] = useState("");
  const shown = findPages(query);
  const body = BODIES[slug];
  return (
    <div className="flex h-full min-h-0">
      <nav
        aria-label={t("layout.section.settings")}
        className="flex w-56 shrink-0 flex-col gap-2 overflow-y-auto border-r border-line px-3 py-4"
      >
        <h1 className="px-2 text-lg font-medium">{t("layout.section.settings")}</h1>
        <Input
          type="search"
          aria-label={t("web.settings.search")}
          placeholder={t("web.settings.search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="h-8"
        />
        <ul className="flex flex-col gap-0.5">
          {shown.map((p) => (
            <li key={p.slug}>
              <Link
                to="/settings/$section"
                params={{ section: p.slug }}
                aria-current={p.slug === slug ? "page" : undefined}
                className={cn(
                  "block rounded-md px-2 py-1.5 text-sm",
                  p.slug === slug
                    ? "bg-surface-sunken font-medium text-ink"
                    : "text-ink-muted hover:bg-surface-sunken/60 hover:text-ink",
                  p.coming && "text-ink-faint",
                )}
              >
                {p.label()}
              </Link>
            </li>
          ))}
        </ul>
      </nav>
      <main className="min-w-0 flex-1 overflow-y-auto">
        <div className="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-6">
          {page && <h2 className="text-xl font-medium">{page.label()}</h2>}
          {body ? (
            body()
          ) : page?.coming ? (
            <NotBuiltYet coming={page.coming()} />
          ) : page ? (
            <NotBuiltYet coming={t("settings.coming.notYet")} />
          ) : (
            <p className="text-sm text-ink-muted">{t("web.settings.unknown")}</p>
          )}
        </div>
      </main>
    </div>
  );
}

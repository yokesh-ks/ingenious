import { Link } from "@tanstack/react-router";
import { t } from "@/i18n";
import { cn } from "@/lib/utils";
import { SecurityBot } from "./bot";
import { Connections } from "./connections";
import { Findings } from "./findings";
import { Overview } from "./overview";
import { RedTeaming } from "./red-team";
import { Scans } from "./scans";
import { Sessions } from "./sessions";

export const SECTIONS = [
  "overview",
  "findings",
  "threats",
  "red-teaming",
  "security-bot",
  "connections",
  "scans",
  "sessions",
] as const;
export type SecuritySection = (typeof SECTIONS)[number];

/** An address's section; anything unknown opens the overview. */
export const sectionOf = (slug: string | undefined): SecuritySection =>
  (SECTIONS as readonly string[]).includes(slug ?? "") ? (slug as SecuritySection) : "overview";

const LABEL: Record<SecuritySection, () => [string, string]> = {
  overview: () => [t("security.section.overview"), t("security.about.overview")],
  findings: () => [t("security.section.findings"), t("security.about.findings")],
  threats: () => [t("security.section.threats"), t("security.about.threats")],
  "red-teaming": () => [t("security.section.redTeaming"), t("security.about.redTeaming")],
  "security-bot": () => [t("security.section.securityBot"), t("security.about.securityBot")],
  connections: () => [t("security.section.connections"), t("security.about.connections")],
  scans: () => [t("security.section.scans"), t("security.about.scans")],
  sessions: () => [t("security.section.sessions"), t("security.about.sessions")],
};

function Body({ section }: { section: SecuritySection }) {
  switch (section) {
    case "overview":
      return <Overview />;
    case "findings":
      return <Findings key="findings" threats={false} />;
    case "threats":
      return <Findings key="threats" threats />;
    case "red-teaming":
      return <RedTeaming />;
    case "security-bot":
      return <SecurityBot />;
    case "connections":
      return <Connections />;
    case "scans":
      return <Scans />;
    case "sessions":
      return <Sessions />;
  }
}

/** The Security Hub: eight sections, each at its own address. */
export function SecurityPage({ section: slug }: { section?: string }) {
  const section = sectionOf(slug);
  const [title, about] = LABEL[section]();
  return (
    <div className="flex h-full min-h-0 flex-col overflow-y-auto">
      <header className="px-6 pt-6">
        <h1 className="text-xl font-medium">{t("layout.section.security")}</h1>
      </header>
      <div className="flex flex-col gap-6 px-6 py-4 md:flex-row">
        <nav
          aria-label={t("security.page.sections")}
          className="flex shrink-0 flex-row flex-wrap gap-1 md:w-44 md:flex-col"
        >
          {SECTIONS.map((s) => (
            <Link
              key={s}
              to="/security/$section"
              params={{ section: s }}
              aria-current={s === section ? "page" : undefined}
              className={cn(
                "rounded-md px-3 py-1.5 text-sm",
                s === section
                  ? "bg-surface-sunken font-medium text-ink"
                  : "text-ink-muted hover:bg-surface-sunken/60 hover:text-ink",
              )}
            >
              {LABEL[s]()[0]}
            </Link>
          ))}
        </nav>
        <section aria-label={title} className="flex min-w-0 flex-1 flex-col gap-4">
          <div>
            <h2 className="text-lg font-medium">{title}</h2>
            <p className="text-sm text-ink-muted">{about}</p>
          </div>
          <Body section={section} />
        </section>
      </div>
    </div>
  );
}

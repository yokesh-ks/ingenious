import { Link, useRouterState } from "@tanstack/react-router";
import { PanelLeftClose, PanelLeftOpen } from "lucide-react";
import { t } from "@/i18n";
import { cn } from "@/lib/utils";
import { setShellPrefs, useShellPrefs } from "./prefs";
import { SECTIONS, sectionOf } from "./sections";

/** The SideRail: the nine features, dark in both themes. */
export function Rail() {
  const { railCollapsed } = useShellPrefs();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const active = sectionOf(pathname)?.id;
  return (
    <nav
      aria-label={t("layout.appRail.sections")}
      className={cn(
        "flex h-full flex-col items-stretch gap-1 bg-rail py-3 text-on-rail-muted transition-[width] duration-200",
        railCollapsed ? "w-14" : "w-[var(--rail-width)] max-md:w-14",
      )}
    >
      <Link to="/" className="mx-auto mb-2 block size-8" aria-label={t("web.page.home")}>
        <img src="/clan-mark.svg" alt="" className="size-8" />
      </Link>
      {SECTIONS.map((section) => {
        const Icon = section.icon;
        const on = section.id === active;
        return (
          <Link
            key={section.id}
            to={section.to}
            aria-current={on ? "page" : undefined}
            title={railCollapsed ? t(section.label) : undefined}
            className={cn(
              "mx-1.5 flex flex-col items-center gap-1 rounded-md py-1.5 text-[10px] leading-tight hover:bg-rail-raised hover:text-on-rail",
              section.id === "settings" && "mt-auto",
              on && "bg-rail-raised text-on-rail",
            )}
          >
            <Icon className="size-5" aria-hidden="true" />
            {railCollapsed ? (
              <span className="sr-only">{t(section.label)}</span>
            ) : (
              <span>{t(section.label)}</span>
            )}
          </Link>
        );
      })}
      <button
        type="button"
        onClick={() => setShellPrefs({ railCollapsed: !railCollapsed })}
        className="mx-auto mt-1 rounded-md p-1.5 hover:bg-rail-raised hover:text-on-rail"
        aria-label={railCollapsed ? t("web.shell.expandRail") : t("web.shell.collapseRail")}
      >
        {railCollapsed ? (
          <PanelLeftOpen className="size-4" />
        ) : (
          <PanelLeftClose className="size-4" />
        )}
      </button>
    </nav>
  );
}

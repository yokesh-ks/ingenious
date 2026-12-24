import { useRouterState } from "@tanstack/react-router";
import { Focus, Moon, Search, Sun } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Kbd } from "@/components/ui/kbd";
import { t } from "@/i18n";
import { useTheme } from "@/lib/theme";
import { usePalette } from "./palette";
import { Pomodoro } from "./pomodoro";
import { setShellPrefs, useShellPrefs } from "./prefs";
import { sectionOf } from "./sections";

/** The thin bar over every screen: where you are, the palette, Focus Mode and the inbox. */
export function TopBar({ inbox }: { inbox?: ReactNode }) {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const section = sectionOf(pathname);
  const palette = usePalette();
  const { focus } = useShellPrefs();
  const { theme, setTheme } = useTheme();
  return (
    <header className="flex h-[var(--topbar-height)] shrink-0 items-center gap-2 border-b border-line bg-surface px-3">
      <span className="min-w-0 truncate text-sm font-medium">
        {section ? t(section.label) : t("web.page.home")}
      </span>
      <button
        type="button"
        onClick={palette.open}
        className="mx-auto flex h-7 w-full max-w-sm items-center gap-2 rounded-md border border-line bg-background px-2.5 text-sm text-ink-muted hover:border-line-strong"
      >
        <Search className="size-4" aria-hidden="true" />
        <span className="flex-1 truncate text-left">{t("palette.placeholder")}</span>
        <Kbd>⌘K</Kbd>
      </button>
      {focus && <Pomodoro />}
      <Button
        variant={focus ? "secondary" : "ghost"}
        size="icon-sm"
        aria-pressed={focus}
        aria-label={focus ? t("layout.focusMode.leave") : t("layout.focusMode.enter")}
        onClick={() => setShellPrefs({ focus: !focus })}
      >
        <Focus />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={theme === "dark" ? t("web.shell.useLight") : t("web.shell.useDark")}
        onClick={() => setTheme(theme === "dark" ? "light" : "dark")}
      >
        {theme === "dark" ? <Sun /> : <Moon />}
      </Button>
      {inbox}
    </header>
  );
}

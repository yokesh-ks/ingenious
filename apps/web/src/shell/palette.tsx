import { useNavigate } from "@tanstack/react-router";
import { Focus, Moon, Settings2, Shapes, Sun } from "lucide-react";
import { createContext, type ReactNode, useContext, useEffect, useMemo, useState } from "react";
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandShortcut,
} from "@/components/ui/command";
import { t } from "@/i18n";
import { SETTINGS_PAGES } from "@/features/settings/pages";
import { useTheme } from "@/lib/theme";
import { setShellPrefs, useShellPrefs } from "./prefs";
import { SECTIONS } from "./sections";

/** A command another screen adds to the palette while it is open. */
export type PaletteCommand = {
  id: string;
  label: string;
  group?: string;
  run: () => void;
  shortcut?: string;
};

const PaletteContext = createContext<{ open: () => void } | null>(null);

export function usePalette() {
  const palette = useContext(PaletteContext);
  if (!palette) throw new Error("usePalette needs the shell");
  return palette;
}

/** True for the platform's main modifier: ⌘ on macOS, Ctrl elsewhere. */
export const isMod = (e: KeyboardEvent) =>
  navigator.platform.startsWith("Mac") ? e.metaKey : e.ctrlKey;

/** The command palette: global search and commands (PRD §6.2). */
export function PaletteProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const navigate = useNavigate();
  const { theme, setTheme } = useTheme();
  const { focus } = useShellPrefs();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (isMod(e) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen((o) => !o);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const api = useMemo(() => ({ open: () => setOpen(true) }), []);

  const run = (action: () => void) => {
    setOpen(false);
    action();
  };

  return (
    <PaletteContext.Provider value={api}>
      {children}
      <CommandDialog open={open} onOpenChange={setOpen}>
        <Command>
          <CommandInput placeholder={t("palette.placeholder")} />
          <CommandList>
            <CommandEmpty>{t("palette.noResults")}</CommandEmpty>
            <CommandGroup heading={t("layout.appRail.sections")}>
              {SECTIONS.map((section) => {
                const Icon = section.icon;
                return (
                  <CommandItem
                    key={section.id}
                    onSelect={() => run(() => void navigate({ to: section.to }))}
                  >
                    <Icon />
                    {t("palette.command.open", { name: t(section.label) })}
                  </CommandItem>
                );
              })}
            </CommandGroup>
            <CommandGroup heading={t("layout.section.settings")}>
              {SETTINGS_PAGES.map((page) => (
                <CommandItem
                  key={page.slug}
                  value={`settings ${page.slug} ${page.label()}`}
                  onSelect={() =>
                    run(
                      () =>
                        void navigate({ to: "/settings/$section", params: { section: page.slug } }),
                    )
                  }
                >
                  <Settings2 />
                  {t("web.settings.open", { name: page.label() })}
                </CommandItem>
              ))}
            </CommandGroup>
            <CommandGroup heading={t("palette.commands")}>
              <CommandItem onSelect={() => run(() => void navigate({ to: "/artifacts" }))}>
                <Shapes />
                {t("palette.command.open", { name: t("layout.section.artifacts") })}
              </CommandItem>
              <CommandItem onSelect={() => run(() => setShellPrefs({ focus: !focus }))}>
                <Focus />
                {focus ? t("layout.focusMode.leave") : t("layout.focusMode.enter")}
                <CommandShortcut>⇧⌘F</CommandShortcut>
              </CommandItem>
              <CommandItem
                onSelect={() => run(() => setTheme(theme === "dark" ? "light" : "dark"))}
              >
                {theme === "dark" ? <Sun /> : <Moon />}
                {theme === "dark" ? t("web.shell.useLight") : t("web.shell.useDark")}
              </CommandItem>
            </CommandGroup>
          </CommandList>
        </Command>
      </CommandDialog>
    </PaletteContext.Provider>
  );
}

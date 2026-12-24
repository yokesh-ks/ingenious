import type { ReactNode } from "react";
import { useEffect } from "react";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Toaster } from "@/components/ui/sonner";
import { isMod, PaletteProvider } from "./palette";
import { setShellPrefs, useShellPrefs } from "./prefs";
import { Rail } from "./rail";
import { TopBar } from "./topbar";

/** Keyboard shortcuts the whole app shares. */
function useShortcuts() {
  const prefs = useShellPrefs();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!isMod(e)) return;
      if (e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        setShellPrefs({ focus: !prefs.focus });
      } else if (e.key.toLowerCase() === "b") {
        e.preventDefault();
        setShellPrefs({ railCollapsed: !prefs.railCollapsed });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [prefs.focus, prefs.railCollapsed]);
}

/** The app around every feature screen (#748). */
export function Shell({ children, inbox }: { children: ReactNode; inbox?: ReactNode }) {
  const { focus } = useShellPrefs();
  useShortcuts();
  return (
    <TooltipProvider delayDuration={300}>
      <PaletteProvider>
        <div className="flex h-dvh overflow-hidden bg-background">
          {!focus && <Rail />}
          <div className="flex min-w-0 flex-1 flex-col">
            <TopBar inbox={inbox} />
            <main className="min-h-0 flex-1 overflow-auto" data-focus={focus || undefined}>
              {children}
            </main>
          </div>
        </div>
        <Toaster position="bottom-right" />
      </PaletteProvider>
    </TooltipProvider>
  );
}

import { Moon, Sun } from "lucide-react";
import { useState } from "react";
import { currentTheme, setTheme, type Theme } from "@/lib/theme";

/** The app until the router and shell arrive (#738, #748). */
export function App() {
  const [theme, setThemeState] = useState<Theme>(currentTheme);
  const next: Theme = theme === "dark" ? "light" : "dark";
  return (
    <div className="grid min-h-dvh grid-cols-[var(--rail-width)_1fr]">
      <nav aria-label="Features" className="bg-rail" />
      <main className="flex flex-col gap-4 p-8">
        <h1 className="text-[length:var(--text-lg)] font-medium">Ingenious</h1>
        <p className="text-ink-muted">The new interface is being built.</p>
        <button
          type="button"
          className="w-fit rounded-md border border-line-strong bg-surface px-3 py-1.5 text-sm"
          onClick={() => {
            setTheme(next);
            setThemeState(next);
          }}
        >
          {theme === "dark" ? (
            <Sun className="mr-2 inline size-4" />
          ) : (
            <Moon className="mr-2 inline size-4" />
          )}
          {next === "dark" ? "Use dark theme" : "Use light theme"}
        </button>
      </main>
    </div>
  );
}

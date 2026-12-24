import { useSyncExternalStore } from "react";

export type Theme = "light" | "dark";

const KEY = "ingenious-theme";
const listeners = new Set<() => void>();

/** The theme the document shows now. */
export function currentTheme(): Theme {
  return document.documentElement.dataset.theme === "dark" ? "dark" : "light";
}

/** Shows and remembers a theme. */
export function setTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
  try {
    localStorage.setItem(KEY, theme);
  } catch {
    // Storage can be off; the theme still applies for this visit.
  }
  for (const listener of listeners) listener();
}

/** The theme in use, and a way to change it; re-renders on change. */
export function useTheme() {
  const theme = useSyncExternalStore((notify) => {
    listeners.add(notify);
    return () => listeners.delete(notify);
  }, currentTheme);
  return { theme, setTheme };
}

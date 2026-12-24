export type Theme = "light" | "dark";

const KEY = "ingenious-theme";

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
}

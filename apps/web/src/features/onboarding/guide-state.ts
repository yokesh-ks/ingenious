/** Remembers in this browser that the first-run guide was put away (PRD §6.2 Onboarding). */
const STORAGE_KEY = "ingenious.onboarding-dismissed";

export function isGuideDismissed(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === "true";
  } catch {
    return false;
  }
}

/** Keeps the guide away from now on: it does not come back on its own. */
export function dismissGuide() {
  try {
    localStorage.setItem(STORAGE_KEY, "true");
  } catch {
    // Without storage the guide only stays away until the page reloads.
  }
}

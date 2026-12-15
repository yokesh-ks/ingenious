import { useSyncExternalStore } from "react";

const STORAGE_KEY = "ingenious-notifications-enabled";

// In-memory fallback when storage is disabled.
let unsaved = true;
const listeners = new Set<() => void>();

function getEnabled(): boolean {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored === null) return unsaved;
    return stored !== "false";
  } catch {
    return unsaved;
  }
}

function setEnabled(enabled: boolean) {
  unsaved = enabled;
  try {
    localStorage.setItem(STORAGE_KEY, String(enabled));
  } catch {
    // ignore - e.g. storage disabled
  }
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Whether browser notifications are enabled (defaults to true). */
export function useNotificationsEnabled(): [boolean, (v: boolean) => void] {
  const enabled = useSyncExternalStore(subscribe, getEnabled);
  return [enabled, setEnabled];
}

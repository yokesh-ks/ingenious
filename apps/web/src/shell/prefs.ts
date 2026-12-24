import { useSyncExternalStore } from "react";

/** Layout choices that last between visits on this device. */
export type ShellPrefs = {
  railCollapsed: boolean;
  focus: boolean;
  workMinutes: number;
  breakMinutes: number;
  /** Desktop notifications for approvals while the app is in the background. */
  notifications: boolean;
};

const KEY = "ingenious-shell";
const DEFAULTS: ShellPrefs = {
  railCollapsed: false,
  focus: false,
  workMinutes: 25,
  breakMinutes: 5,
  notifications: true,
};
const listeners = new Set<() => void>();
let current: ShellPrefs = read();

function read(): ShellPrefs {
  try {
    return {
      ...DEFAULTS,
      ...(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<ShellPrefs>),
    };
  } catch {
    return DEFAULTS;
  }
}

export function setShellPrefs(change: Partial<ShellPrefs>): void {
  current = { ...current, ...change };
  try {
    localStorage.setItem(KEY, JSON.stringify(current));
  } catch {
    // Storage can be off; the choice lasts for this visit.
  }
  for (const listener of listeners) listener();
}

/** For tests: forget saved choices. */
export function resetShellPrefs(): void {
  current = DEFAULTS;
  for (const listener of listeners) listener();
}

/** The saved choices, for code outside React. */
export const shellPrefs = (): ShellPrefs => current;

export function useShellPrefs(): ShellPrefs {
  return useSyncExternalStore(
    (notify) => {
      listeners.add(notify);
      return () => listeners.delete(notify);
    },
    () => current,
  );
}

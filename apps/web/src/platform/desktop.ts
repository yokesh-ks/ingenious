import type { Platform } from "./platform";
import { inDesktopShell, tauriPlatform } from "./tauri";

/**
 * The desktop shell's answers (#770): the Tauri platform inside the shell.
 * A test or an embedding app may put its own on `window` first.
 */
declare global {
  interface Window {
    __INGENIOUS_DESKTOP__?: Platform;
  }
}

export function desktopPlatform(): Platform | undefined {
  if (typeof window === "undefined") return undefined;
  // oxlint-disable-next-line no-underscore-dangle -- the name a test or embedding app injects
  return window.__INGENIOUS_DESKTOP__ ?? (inDesktopShell() ? tauriPlatform : undefined);
}

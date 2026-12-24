import type { Platform } from "./platform";

/**
 * The desktop shell (#770) puts its platform answers on `window` before the
 * app starts. Until a shell exists the web answers apply everywhere.
 */
declare global {
  interface Window {
    __INGENIOUS_DESKTOP__?: Platform;
  }
}

export function desktopPlatform(): Platform | undefined {
  // oxlint-disable-next-line no-underscore-dangle -- the name the shell injects
  return typeof window === "undefined" ? undefined : window.__INGENIOUS_DESKTOP__;
}

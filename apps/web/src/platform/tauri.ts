import { invoke, isTauri } from "@tauri-apps/api/core";
import { disable, enable } from "@tauri-apps/plugin-autostart";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { getCurrent, onOpenUrl } from "@tauri-apps/plugin-deep-link";
import { open } from "@tauri-apps/plugin-dialog";
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { openUrl } from "@tauri-apps/plugin-opener";
import { type Answer, ok, type Platform, unavailable } from "./platform";

/** Whether the app runs in the desktop shell (apps/desktop, #770). */
export const inDesktopShell = (): boolean => typeof window !== "undefined" && isTauri();

const failed = (): Answer<never> => unavailable("not-allowed");

/**
 * The desktop shell's answers, through its Tauri plugins and the
 * `set_tray_gauge` command. The shell keeps the window's size and place
 * itself, so `windowState` has nothing for views to restore.
 */
export const tauriPlatform: Platform = {
  kind: "desktop",
  async pickFolder() {
    try {
      const picked = await open({ directory: true, multiple: false });
      return ok(typeof picked === "string" ? picked : null);
    } catch {
      return failed();
    }
  },
  // The shell's notifications cannot report a click, so `onClick` is unused.
  async notify(notice) {
    try {
      let granted = await isPermissionGranted();
      if (!granted) granted = (await requestPermission()) === "granted";
      if (!granted) return unavailable("not-allowed");
      sendNotification({ title: notice.title, body: notice.body });
      return ok(undefined);
    } catch {
      return failed();
    }
  },
  async copyText(text) {
    try {
      await writeText(text);
      return ok(undefined);
    } catch {
      return failed();
    }
  },
  openExternal(url) {
    if (!/^(https?:|mailto:)/.test(url)) return unavailable("not-allowed");
    void openUrl(url).catch(() => undefined);
    return ok(undefined);
  },
  onDeepLink(listener) {
    let stopped = false;
    let stop: (() => void) | undefined;
    // A link that opened the app comes first, then each one sent while it runs.
    void getCurrent()
      .then((urls) => {
        if (!stopped) for (const url of urls ?? []) listener(url);
      })
      .catch(() => undefined);
    void onOpenUrl((urls) => {
      for (const url of urls) listener(url);
    })
      .then((unlisten) => {
        if (stopped) unlisten();
        else stop = unlisten;
      })
      .catch(() => undefined);
    return () => {
      stopped = true;
      stop?.();
    };
  },
  setTrayGauge(ratio, tooltip) {
    void invoke("set_tray_gauge", { ratio, tooltip }).catch(() => undefined);
    return ok(undefined);
  },
  async setStartAtLogin(on) {
    try {
      await (on ? enable() : disable());
      return ok(undefined);
    } catch {
      return failed();
    }
  },
  windowState: () => ok(null),
};

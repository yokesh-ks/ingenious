import { type Answer, ok, type Platform, unavailable } from "./platform";

/** The browser's answers. Features only a desktop has say why they are missing. */
export const webPlatform: Platform = {
  kind: "web",
  pickFolder: async () => unavailable("not-on-web"),
  async notify(notice, onClick): Promise<Answer<void>> {
    if (typeof Notification === "undefined") return unavailable("not-supported");
    let permission = Notification.permission;
    if (permission === "default") permission = await Notification.requestPermission();
    if (permission !== "granted") return unavailable("not-allowed");
    const shown = new Notification(notice.title, { body: notice.body, tag: notice.tag });
    shown.onclick = () => {
      window.focus();
      onClick?.();
    };
    return ok(undefined);
  },
  async copyText(text) {
    if (!navigator.clipboard) return unavailable("not-supported");
    try {
      await navigator.clipboard.writeText(text);
      return ok(undefined);
    } catch {
      return unavailable("not-allowed");
    }
  },
  openExternal(url) {
    if (!/^(https?:|mailto:)/.test(url)) return unavailable("not-allowed");
    window.open(url, "_blank", "noopener,noreferrer");
    return ok(undefined);
  },
  onDeepLink: () => () => {},
  setTrayGauge: () => unavailable("not-on-web"),
  setStartAtLogin: async () => unavailable("not-on-web"),
  windowState: () => unavailable("not-on-web"),
};

import { ok, type Platform, unavailable } from "./platform";

/** A platform for tests that records what views asked for. */
export function fakePlatform(overrides: Partial<Platform> = {}) {
  const calls: Array<[string, unknown]> = [];
  const links = new Set<(url: string) => void>();
  const platform: Platform = {
    kind: "desktop",
    pickFolder: async () => (calls.push(["pickFolder", null]), ok("/home/me/project")),
    notify: async (notice) => (calls.push(["notify", notice]), ok(undefined)),
    copyText: async (text) => (calls.push(["copyText", text]), ok(undefined)),
    openExternal: (url) => (calls.push(["openExternal", url]), ok(undefined)),
    onDeepLink: (listener) => {
      links.add(listener);
      return () => links.delete(listener);
    },
    setTrayGauge: (ratio) => (calls.push(["setTrayGauge", ratio]), ok(undefined)),
    setStartAtLogin: async (on) => (calls.push(["setStartAtLogin", on]), ok(undefined)),
    windowState: () => unavailable("not-supported"),
    ...overrides,
  };
  return { platform, calls, openLink: (url: string) => links.forEach((l) => l(url)) };
}

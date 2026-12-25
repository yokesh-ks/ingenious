import { tauriPlatform } from "./tauri";

const { calls, record, links } = vi.hoisted(() => {
  const seen: Array<[string, unknown]> = [];
  return {
    calls: seen,
    record:
      (name: string, result?: unknown) =>
      async (...args: unknown[]) => {
        seen.push([name, args.length > 1 ? args : args[0]]);
        return result;
      },
    // The shell's handler for links sent while the app runs.
    links: {} as { open?: (urls: string[]) => void },
  };
});

vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: record("invoke"),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: record("open", "/work/api") }));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({ writeText: record("writeText") }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: record("openUrl") }));
vi.mock("@tauri-apps/plugin-autostart", () => ({
  enable: record("enable"),
  disable: record("disable"),
}));
vi.mock("@tauri-apps/plugin-notification", () => ({
  isPermissionGranted: async () => false,
  requestPermission: async () => "granted",
  sendNotification: (notice: unknown) => calls.push(["sendNotification", notice]),
}));
vi.mock("@tauri-apps/plugin-deep-link", () => ({
  getCurrent: async () => ["ingenious://pair?code=1"],
  onOpenUrl: async (handler: (urls: string[]) => void) => {
    links.open = handler;
    return () => {
      links.open = undefined;
    };
  },
}));

describe("the desktop shell's platform answers", () => {
  beforeEach(() => {
    calls.length = 0;
  });

  it("picks folders, copies, notifies and starts at login through the shell", async () => {
    expect(await tauriPlatform.pickFolder()).toEqual({ available: true, value: "/work/api" });
    expect(calls[0]).toEqual(["open", { directory: true, multiple: false }]);
    await tauriPlatform.copyText("hi");
    await tauriPlatform.notify({ title: "Done", body: "Tests pass" });
    await tauriPlatform.setStartAtLogin(true);
    await tauriPlatform.setStartAtLogin(false);
    expect(calls.slice(1).map(([name]) => name)).toEqual([
      "writeText",
      "sendNotification",
      "enable",
      "disable",
    ]);
    expect(tauriPlatform.windowState()).toEqual({ available: true, value: null });
  });

  it("opens only web and mail links, and sends the tray gauge", () => {
    expect(tauriPlatform.openExternal("javascript:alert(1)")).toEqual({
      available: false,
      reason: "not-allowed",
    });
    expect(tauriPlatform.openExternal("https://example.com").available).toBe(true);
    tauriPlatform.setTrayGauge(0.5, "Claude: 50%");
    expect(calls).toEqual([
      ["openUrl", "https://example.com"],
      ["invoke", ["set_tray_gauge", { ratio: 0.5, tooltip: "Claude: 50%" }]],
    ]);
  });

  it("hands on the link that opened the app and each later one, until stopped", async () => {
    const seen: string[] = [];
    const stop = tauriPlatform.onDeepLink((url) => seen.push(url));
    await vi.waitFor(() => expect(links.open).toBeDefined());
    links.open?.(["ingenious://pair?code=2"]);
    await vi.waitFor(() =>
      expect(seen).toEqual(["ingenious://pair?code=1", "ingenious://pair?code=2"]),
    );
    stop();
    expect(links.open).toBeUndefined();
  });
});

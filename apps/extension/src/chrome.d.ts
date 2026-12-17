// The parts of Chrome's extension API this extension calls (ADR 0031).
// Add a declaration here, from https://developer.chrome.com/docs/extensions/reference/api,
// when the extension starts using another call.

declare namespace chrome {
  namespace runtime {
    interface InstalledDetails {
      reason: string;
    }
    const onInstalled: {
      addListener(callback: (details: InstalledDetails) => void): void;
    };
    const onStartup: {
      addListener(callback: () => void): void;
    };
    function getManifest(): { version: string; name: string };
  }

  namespace sidePanel {
    interface PanelBehavior {
      openPanelOnActionClick?: boolean;
    }
    function setPanelBehavior(behavior: PanelBehavior): Promise<void>;
  }
}

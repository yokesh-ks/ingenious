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
    /** The address of a file inside the extension. */
    function getURL(path: string): string;
  }

  namespace i18n {
    /** The browser's interface language, such as en-US. */
    function getUILanguage(): string;
  }

  namespace sidePanel {
    interface PanelBehavior {
      openPanelOnActionClick?: boolean;
    }
    function setPanelBehavior(behavior: PanelBehavior): Promise<void>;
    /** Must be called inside a user gesture, such as a menu click. */
    function open(options: { windowId?: number; tabId?: number }): Promise<void>;
  }

  namespace storage {
    interface StorageArea {
      get(key: string): Promise<Record<string, unknown>>;
      set(items: Record<string, unknown>): Promise<void>;
      remove(key: string): Promise<void>;
    }
    interface StorageChange {
      oldValue?: unknown;
      newValue?: unknown;
    }
    const local: StorageArea;
    /** Kept in memory until the browser closes. */
    const session: StorageArea;
    const onChanged: {
      addListener(callback: (changes: Record<string, StorageChange>, areaName: string) => void): void;
    };
  }

  namespace permissions {
    interface Permissions {
      origins?: string[];
      permissions?: string[];
    }
    function request(permissions: Permissions): Promise<boolean>;
    function contains(permissions: Permissions): Promise<boolean>;
  }

  namespace tabs {
    interface Tab {
      id?: number;
      windowId?: number;
      url?: string;
      title?: string;
    }
    function query(query: { active?: boolean; lastFocusedWindow?: boolean }): Promise<Tab[]>;
    function captureVisibleTab(windowId: number, options: { format: "jpeg" | "png"; quality?: number }): Promise<string>;
    function create(properties: { url: string }): Promise<Tab>;
    function update(tabId: number, properties: { url: string }): Promise<Tab>;
  }

  namespace scripting {
    interface InjectionResult<T> {
      result?: T;
    }
    function executeScript<T>(injection: {
      target: { tabId: number };
      func: () => T;
    }): Promise<InjectionResult<T>[]>;
    function executeScript<T, A extends unknown[]>(injection: {
      target: { tabId: number };
      func: (...args: A) => T;
      args: A;
    }): Promise<InjectionResult<T>[]>;
  }

  namespace contextMenus {
    interface OnClickData {
      menuItemId: string | number;
      selectionText?: string;
      pageUrl?: string;
    }
    function create(properties: { id: string; title: string; contexts: string[] }): void;
    function removeAll(): Promise<void>;
    const onClicked: {
      addListener(callback: (info: OnClickData, tab?: tabs.Tab) => void): void;
    };
  }
}

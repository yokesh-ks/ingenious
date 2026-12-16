import { t } from "@/i18n";
import { ctrlShortcutLabel, primaryShortcutLabel, shortcutLabel } from "@/lib/platform";

export interface Shortcut {
  action: string;
  /** The shortcut's label for the current platform (see `lib/platform.ts`). */
  keys: () => string;
}

/** Every keyboard shortcut the app binds, in the order it was bound (see
 * `components/ui/sidebar.tsx`, `workspace-panel/components/WorkspacePanel.tsx`
 * and `session/components/SessionRowActions.tsx`). */
export const SHORTCUTS: Shortcut[] = [
  {
    get action() {
      return t("settings.shortcut.toggleSidebar");
    },
    keys: () => primaryShortcutLabel("B"),
  },
  {
    get action() {
      return t("settings.shortcut.toggleWorkspacePanel");
    },
    keys: () => shortcutLabel("shift", "B"),
  },
  {
    get action() {
      return t("settings.shortcut.openWorkspaceFiles");
    },
    keys: () => shortcutLabel("alt", "P"),
  },
  {
    get action() {
      return t("settings.shortcut.openANewTerminal");
    },
    keys: () => ctrlShortcutLabel("`"),
  },
  {
    get action() {
      return t("settings.shortcut.toggleFullscreen");
    },
    keys: () => shortcutLabel("alt", "↩"),
  },
  {
    get action() {
      return t("settings.shortcut.splitThePane");
    },
    keys: () => primaryShortcutLabel("\\"),
  },
  {
    get action() {
      return t("settings.shortcut.closeTheTab");
    },
    keys: () => shortcutLabel("alt", "W"),
  },
  {
    get action() {
      return t("settings.shortcut.renameTheSession");
    },
    keys: () => shortcutLabel("alt", "G"),
  },
  {
    get action() {
      return t("settings.shortcut.forkTheSession");
    },
    keys: () => shortcutLabel("shift", "F"),
  },
  {
    get action() {
      return t("settings.shortcut.archiveTheSession");
    },
    keys: () => shortcutLabel("alt", "A"),
  },
];

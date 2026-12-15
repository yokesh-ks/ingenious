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
  { action: "Toggle sidebar", keys: () => primaryShortcutLabel("B") },
  { action: "Toggle workspace panel", keys: () => shortcutLabel("shift", "B") },
  { action: "Open workspace files", keys: () => shortcutLabel("alt", "P") },
  { action: "Open a new terminal", keys: () => ctrlShortcutLabel("`") },
  { action: "Toggle fullscreen", keys: () => shortcutLabel("alt", "↩") },
  { action: "Split the pane", keys: () => primaryShortcutLabel("\\") },
  { action: "Close the tab", keys: () => shortcutLabel("alt", "W") },
  { action: "Rename the session", keys: () => shortcutLabel("alt", "G") },
  { action: "Fork the session", keys: () => shortcutLabel("shift", "F") },
  { action: "Archive the session", keys: () => shortcutLabel("alt", "A") },
];

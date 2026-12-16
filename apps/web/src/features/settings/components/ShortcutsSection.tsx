import { t } from "@/i18n";
import { SHORTCUTS } from "../model/shortcuts";

/** The keyboard shortcuts the app binds, written the way this platform
 * writes them (PRD §6.2 Settings). */
export default function ShortcutsSection() {
  return (
    <section
      aria-label={t("settings.shortcutsSection.keyboardShortcuts")}
      className="flex flex-col rounded-lg border"
    >
      {SHORTCUTS.map(({ action, keys }) => (
        <div
          key={action}
          className="flex items-center justify-between gap-4 border-b px-3 py-2.5 text-sm last:border-b-0"
        >
          <span>{action}</span>
          <kbd className="shrink-0 text-xs text-muted-foreground">{keys()}</kbd>
        </div>
      ))}
    </section>
  );
}

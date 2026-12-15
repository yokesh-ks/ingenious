import { BellIcon, BellOffIcon } from "lucide-react";
import { useNotificationsEnabled } from "@/lib/notifications";

/** Lets the user turn browser notifications on or off. */
export default function NotificationsSection() {
  const [enabled, setEnabled] = useNotificationsEnabled();

  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-muted-foreground">
        When you are away from the tab, Ingenious can send a browser notification when an approval
        is waiting.
      </p>
      <div className="flex items-center justify-between rounded-lg border p-4">
        <div className="flex items-center gap-3">
          {enabled ? (
            <BellIcon className="size-5 text-foreground" aria-hidden="true" />
          ) : (
            <BellOffIcon className="size-5 text-muted-foreground" aria-hidden="true" />
          )}
          <div>
            <p className="text-sm font-medium">Approval notifications</p>
            <p className="text-xs text-muted-foreground">
              {enabled
                ? "On — notifies you when approval is needed"
                : "Off — no notifications will be sent"}
            </p>
          </div>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={enabled}
          onClick={() => setEnabled(!enabled)}
          className={`relative inline-flex h-6 w-11 shrink-0 cursor-pointer rounded-full border-2 border-transparent transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 ${
            enabled ? "bg-foreground" : "bg-input"
          }`}
        >
          <span className="sr-only">
            {enabled ? "Disable notifications" : "Enable notifications"}
          </span>
          <span
            className={`pointer-events-none block size-5 rounded-full bg-background shadow-lg ring-0 transition-transform ${
              enabled ? "translate-x-5" : "translate-x-0"
            }`}
          />
        </button>
      </div>
    </div>
  );
}

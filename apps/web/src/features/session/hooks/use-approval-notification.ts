import { useEffect, useRef } from "react";
import type { SessionItem, ToolItem } from "@/features/session/session-reducer";
import { t } from "@/i18n";
import { useNotificationsEnabled } from "@/lib/notifications";

/**
 * Sends a browser notification when a pending approval exists while the
 * session tab is in the background. Fires at most once per approval card
 * (tracked by call ID). Also fires when the tab hides after an approval
 * arrived while the tab was visible. Requests permission on first need.
 *
 * Uses a fixed tag "approval" so repeated notifications replace each other
 * rather than stacking — one persistent banner signals "approval waiting".
 *
 * Respects the user's notifications preference from Settings; does nothing
 * when notifications are disabled.
 */
export function useApprovalNotification(messages: SessionItem[], projectName: string | undefined) {
  const notifiedRef = useRef<Set<string>>(new Set());
  const [notificationsEnabled] = useNotificationsEnabled();

  useEffect(() => {
    if (!notificationsEnabled || !projectName || !("Notification" in window)) return;
    const name = projectName;

    function checkAndNotify() {
      const newPending = messages.filter(
        (item): item is ToolItem =>
          item.role === "tool" &&
          item.approval?.status === "pending" &&
          !notifiedRef.current.has(item.callId),
      );

      if (newPending.length === 0 || document.visibilityState !== "hidden") return;

      for (const item of newPending) {
        notifiedRef.current.add(item.callId);
      }

      function send() {
        new Notification(name, {
          body: t("session.approvalNotification.approvalNeeded"),
          tag: "approval",
        });
      }

      if (Notification.permission === "granted") {
        send();
      } else if (Notification.permission !== "denied") {
        Notification.requestPermission().then((permission) => {
          if (permission === "granted" && document.visibilityState === "hidden") {
            send();
          }
        });
      }
    }

    checkAndNotify();
    document.addEventListener("visibilitychange", checkAndNotify);
    return () => document.removeEventListener("visibilitychange", checkAndNotify);
  }, [messages, projectName, notificationsEnabled]);
}

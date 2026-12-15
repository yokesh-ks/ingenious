import { useEffect, useRef } from "react";
import type { SessionItem, ToolItem } from "@/features/session/session-reducer";

/**
 * Sends a browser notification when a pending approval arrives while the
 * session tab is in the background. Fires at most once per approval card
 * (tracked by call ID). Requests permission the first time it needs it.
 */
export function useApprovalNotification(messages: SessionItem[], projectName: string | undefined) {
  const notifiedRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    if (!projectName || !("Notification" in window)) return;

    const newPending = messages.filter(
      (item): item is ToolItem =>
        item.role === "tool" &&
        item.approval?.status === "pending" &&
        !notifiedRef.current.has(item.callId),
    );

    if (newPending.length === 0) return;

    for (const item of newPending) {
      notifiedRef.current.add(item.callId);
    }

    if (document.visibilityState !== "hidden") return;

    const name = projectName;
    function send() {
      new Notification(name, { body: "Approval needed", tag: "approval" });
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
  }, [messages, projectName]);
}

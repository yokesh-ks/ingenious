import { request } from "@/api/client";
import type { InboxEvent } from "@/api/types";

/** The Activity Inbox API (PRD 2.0 §8). */
export const inboxApi = {
  list: () => request<InboxEvent[]>("/api/inbox"),
  markRead: (id: string) =>
    request<void>(`/api/inbox/${encodeURIComponent(id)}/read`, { method: "POST" }),
  markAllRead: () => request<void>("/api/inbox/read-all", { method: "POST" }),
};

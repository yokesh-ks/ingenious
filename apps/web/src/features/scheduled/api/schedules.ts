import { post, request } from "@/api/client";
import type { CreateScheduleRequest, Schedule, UpdateScheduleRequest } from "@/api/types";

const route = (id: string) => `/api/schedules/${encodeURIComponent(id)}`;

/** The scheduled chats API (PRD §6.2 Scheduled chats). */
export const schedulesApi = {
  list: () => request<Schedule[]>("/api/schedules"),
  create: (body: CreateScheduleRequest) => post<Schedule>("/api/schedules", body),
  update: (id: string, body: UpdateScheduleRequest) => post<Schedule>(route(id), body, "PATCH"),
  remove: (id: string) => request<void>(route(id), { method: "DELETE" }),
};

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { hostKeys, useHost, useLive } from "@/host";
import { isSessionEvent } from "@/host/events";
import type { Schedule, ScheduleRun, ScheduleTemplate, SessionModel } from "@/protocol";

const enc = encodeURIComponent;
const key = hostKeys.list("schedules");

/** How often the list is read again while open, so new runs and next times show. */
export const REFRESH_MS = 15_000;

export function useSchedules() {
  const host = useHost();
  const live = useLive();
  const client = useQueryClient();
  const list = useQuery({
    queryKey: key,
    queryFn: () => host.get<Schedule[]>("/api/schedules"),
    refetchInterval: REFRESH_MS,
  });
  // A scheduled run starts a session; read the list again when one does.
  useEffect(
    () =>
      live.onBatch(({ messages }) => {
        if (
          messages.some(
            (m) => isSessionEvent(m) && (m.type === "session_started" || m.type === "done"),
          )
        ) {
          void client.invalidateQueries({ queryKey: hostKeys.all("schedules") });
        }
      }),
    [live, client],
  );
  const refresh = () => client.invalidateQueries({ queryKey: hostKeys.all("schedules") });
  const replace = (saved: Schedule) =>
    client.setQueryData<Schedule[]>(key, (now) =>
      (now ?? []).map((s) => (s.id === saved.id ? saved : s)),
    );
  return {
    list,
    create: useMutation({
      mutationFn: (body: object) => host.post<Schedule>("/api/schedules", body),
      onSuccess: refresh,
    }),
    update: useMutation({
      mutationFn: ({ id, body }: { id: string; body: object }) =>
        host.patch<Schedule>(`/api/schedules/${enc(id)}`, body),
      onSuccess: replace,
    }),
    setState: useMutation({
      mutationFn: ({ id, verb }: { id: string; verb: "pause" | "resume" | "end" }) =>
        host.post<Schedule>(`/api/schedules/${enc(id)}/${verb}`),
      onSuccess: replace,
    }),
    run: useMutation({
      mutationFn: (id: string) => host.post(`/api/schedules/${enc(id)}/run`),
      onSuccess: refresh,
    }),
    remove: useMutation({
      mutationFn: (id: string) => host.delete(`/api/schedules/${enc(id)}`),
      onSuccess: refresh,
    }),
    fromTemplate: useMutation({
      mutationFn: ({ id, model }: { id: string; model: SessionModel }) =>
        host.post<Schedule>(`/api/schedules/templates/${enc(id)}`, { model, folder_id: null }),
      onSuccess: refresh,
    }),
  };
}

export function useTemplates() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("schedule-templates"),
    queryFn: () => host.get<ScheduleTemplate[]>("/api/schedules/templates"),
  });
}

export function useRuns(id: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("schedules", `${id}:runs`),
    queryFn: () => host.get<ScheduleRun[]>(`/api/schedules/${enc(id)}/runs`),
    refetchInterval: REFRESH_MS,
  });
}

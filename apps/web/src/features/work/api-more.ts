import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  Customer,
  Timesheet,
  WikiPage,
  WorkAnalytics,
  WorkAutomation,
  WorkAutomationRun,
  WorkBurnup,
  WorkDashboard,
  WorkItem,
  WorkItemProperty,
  WorkItemSession,
  WorkItemType,
  WorkLogs,
  WorkPropertyKind,
  WorkTemplate,
  WorkWidget,
} from "@/protocol";
import { itemPath } from "./api";

const enc = encodeURIComponent;

/** A list read from `path`, with create, save (PUT or PATCH) and delete under `path/{id}`. */
function useCollection<T extends { id: string }>(
  resource: string,
  path: string,
  save: "put" | "patch" = "put",
) {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.list(resource);
  const list = useQuery({ queryKey: key, queryFn: () => host.get<T[]>(path) });
  const refresh = () => client.invalidateQueries({ queryKey: key });
  return {
    list,
    create: useMutation({
      mutationFn: (body: object) => host.post<T>(path, body),
      onSuccess: refresh,
    }),
    save: useMutation({
      mutationFn: ({ id, body }: { id: string; body: object }) =>
        save === "put"
          ? host.put<T>(`${path}/${enc(id)}`, body)
          : host.patch<T>(`${path}/${enc(id)}`, body),
      onSuccess: refresh,
    }),
    remove: useMutation({
      mutationFn: (id: string) => host.delete(`${path}/${enc(id)}`),
      onSuccess: refresh,
    }),
  };
}

export const useCustomers = () => useCollection<Customer>("customers", "/api/customers");
export const useWikiPages = () => useCollection<WikiPage>("wiki-pages", "/api/wiki-pages", "patch");
export const useDashboards = () =>
  useCollection<WorkDashboard>("work-dashboards", "/api/work-dashboards");
export const useAutomations = () =>
  useCollection<WorkAutomation>("work-automations", "/api/work-automations");
export const useTemplates = () =>
  useCollection<WorkTemplate>("work-templates", "/api/work-templates");

export function useAutomationRuns() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("work-automation-runs"),
    queryFn: () => host.get<WorkAutomationRun[]>("/api/work-automations/runs?limit=50"),
  });
}

/** Starts a new item from a template. */
export function useUseTemplate() {
  const host = useHost();
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ id, title }: { id: string; title: string | null }) =>
      host.post<WorkItem>(`/api/work-templates/${enc(id)}/items`, { title, project_id: null }),
    onSuccess: () =>
      Promise.all([
        client.invalidateQueries({ queryKey: hostKeys.all("work-items") }),
        client.invalidateQueries({ queryKey: hostKeys.list("work-automation-runs") }),
      ]),
  });
}

export function useAnalytics(days: number) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("work-analytics", { days }),
    queryFn: () => host.get<WorkAnalytics>(`/api/work-analytics?days=${days}`),
  });
}

export function useBurnup(cycle: string | null) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("work-burnup", cycle ?? ""),
    queryFn: () => host.get<WorkBurnup>(`/api/work-cycles/${enc(cycle ?? "")}/burnup`),
    enabled: cycle !== null,
  });
}

export type Widget = WorkWidget;

export function useItemTypes() {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.list("work-item-types");
  const list = useQuery({
    queryKey: key,
    queryFn: () => host.get<WorkItemType[]>("/api/work-item-types"),
  });
  const refresh = () => client.invalidateQueries({ queryKey: key });
  return {
    list,
    create: useMutation({
      mutationFn: (name: string) => host.post<WorkItemType>("/api/work-item-types", { name }),
      onSuccess: refresh,
    }),
    remove: useMutation({
      mutationFn: (typeKey: string) => host.delete(`/api/work-item-types/${enc(typeKey)}`),
      onSuccess: refresh,
    }),
    addProperty: useMutation({
      mutationFn: ({
        type,
        ...body
      }: {
        type: string;
        name: string;
        kind: WorkPropertyKind;
        options: string[];
      }) => host.post<WorkItemProperty>(`/api/work-item-types/${enc(type)}/properties`, body),
      onSuccess: refresh,
    }),
    removeProperty: useMutation({
      mutationFn: (id: string) => host.delete(`/api/work-item-properties/${enc(id)}`),
      onSuccess: refresh,
    }),
  };
}

/** Time logged on one item: entries, total and the timer. */
export function useWorkLogs(item: string) {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("worklogs", item);
  const base = itemPath(item);
  const logs = useQuery({ queryKey: key, queryFn: () => host.get<WorkLogs>(`${base}/worklogs`) });
  const set = (next: WorkLogs) => client.setQueryData(key, next);
  return {
    logs,
    add: useMutation({
      mutationFn: (body: { minutes: number; note: string }) =>
        host.post<WorkLogs>(`${base}/worklogs`, body),
      onSuccess: set,
    }),
    timer: useMutation({
      mutationFn: (running: boolean) =>
        host.post<WorkLogs>(`${base}/timer/${running ? "stop" : "start"}`),
      onSuccess: set,
    }),
    remove: useMutation({
      mutationFn: (id: string) => host.delete<WorkLogs>(`/api/worklogs/${enc(id)}`),
      onSuccess: (next) => (next ? set(next) : client.invalidateQueries({ queryKey: key })),
    }),
  };
}

export type Range = { from: string; to: string; offset: number };

export function useTimesheet(range: Range) {
  const host = useHost();
  const client = useQueryClient();
  const query = `from=${range.from}&to=${range.to}&offset=${range.offset}`;
  const key = hostKeys.list("timesheet", range);
  const sheet = useQuery({
    queryKey: key,
    queryFn: () => host.get<Timesheet>(`/api/timesheet?${query}`),
  });
  return {
    sheet,
    /** Saves the timesheet as a CSV or Excel file. */
    download: async (format: "csv" | "xlsx") => {
      const file = await host.download(`/api/timesheet/export?${query}&format=${format}`);
      const link = document.createElement("a");
      link.href = URL.createObjectURL(file);
      link.download = `timesheet-${range.from}-${range.to}.${format}`;
      link.click();
      URL.revokeObjectURL(link.href);
    },
    act: useMutation({
      mutationFn: (action: "submit" | "approve") =>
        host.post<Timesheet>(`/api/timesheet/${action}`, range),
      onSuccess: (next) => client.setQueryData(key, next),
    }),
    entry: useMutation({
      mutationFn: ({ id, action }: { id: string; action: "approve" | "send-back" }) =>
        host.post(`/api/worklogs/${enc(id)}/${action}`, {}),
      onSuccess: () => client.invalidateQueries({ queryKey: key }),
    }),
  };
}

/** The customers linked to one item. */
export function useItemCustomers(item: string) {
  const host = useHost();
  const client = useQueryClient();
  const path = `${itemPath(item)}/customers`;
  const key = hostKeys.detail("item-customers", item);
  const linked = useQuery({ queryKey: key, queryFn: () => host.get<Customer[]>(path) });
  const set = (next: Customer[]) => client.setQueryData(key, next);
  return {
    linked,
    link: useMutation({
      mutationFn: (id: string) => host.post<Customer[]>(path, { customer_id: id }),
      onSuccess: set,
    }),
    unlink: useMutation({
      mutationFn: (id: string) => host.delete<Customer[]>(`${path}/${enc(id)}`),
      onSuccess: set,
    }),
  };
}

/** Sessions started from one item. */
export function useItemSessions(item: string) {
  const host = useHost();
  const client = useQueryClient();
  const path = `${itemPath(item)}/sessions`;
  const key = hostKeys.detail("item-sessions", item);
  const sessions = useQuery({ queryKey: key, queryFn: () => host.get<WorkItemSession[]>(path) });
  return {
    sessions,
    start: useMutation({
      mutationFn: (parent: string | null) =>
        host.post<WorkItemSession>(path, { parent_session_id: parent, message: null }),
      onSuccess: () => client.invalidateQueries({ queryKey: key }),
    }),
  };
}

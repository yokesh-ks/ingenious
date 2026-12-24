import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  Project,
  WorkCycle,
  WorkInitiative,
  WorkItem,
  WorkItemFilters,
  WorkItemPriority,
  WorkItemRelations,
  WorkItemState,
  WorkModule,
  WorkOrderBy,
  WorkRelationKind,
  WorkRelease,
  WorkState,
  WorkStateGroup,
  WorkView,
  WorkViewDisplay,
} from "@/protocol";

const enc = encodeURIComponent;
export const itemPath = (id: string) => `/api/work-items/${enc(id)}`;

/** Filters that match every item. */
export const noFilters = (): WorkItemFilters => ({
  states: [],
  priorities: [],
  labels: [],
  item_types: [],
  project_ids: [],
  start_from: null,
  start_to: null,
  due_from: null,
  due_to: null,
  search: null,
  with_pull_request: null,
  agents: [],
  properties: [],
  customer_ids: [],
});

export const defaultDisplay = (): WorkViewDisplay => ({
  layout: "list",
  group_by: "none",
  order_by: "updated",
  properties: [],
});

const keys = {
  items: hostKeys.all("work-items"),
  views: hostKeys.list("work-views"),
  states: (project: string) => hostKeys.list("work-states", { project }),
  cycles: hostKeys.list("work-cycles"),
  modules: hostKeys.list("work-modules"),
  initiatives: hostKeys.list("work-initiatives"),
  releases: hostKeys.list("work-releases"),
  bin: (which: "trash" | "archived") => hostKeys.list("work-items", { bin: which }),
  relations: (id: string) => hostKeys.detail("work-relations", id),
};

export function useWorkItems(filters: WorkItemFilters, orderBy: WorkOrderBy) {
  const host = useHost();
  return useQuery({
    queryKey: [...keys.items, "query", { filters, orderBy }],
    queryFn: () => host.post<WorkItem[]>("/api/work-items/query", { filters, order_by: orderBy }),
  });
}

/** Item changes; every write refreshes the lists and groups that show items. */
export function useItemActions() {
  const host = useHost();
  const client = useQueryClient();
  const refresh = () =>
    Promise.all(
      [keys.items, keys.cycles, keys.modules, keys.initiatives, keys.releases].map((queryKey) =>
        client.invalidateQueries({ queryKey }),
      ),
    );
  const create = useMutation({
    mutationFn: (body: { title: string; state?: WorkItemState }) =>
      host.post<WorkItem>("/api/work-items", body),
    onSuccess: refresh,
  });
  const update = useMutation({
    mutationFn: ({ id, patch }: { id: string; patch: Partial<Omit<WorkItem, "id">> }) =>
      host.patch<WorkItem>(itemPath(id), patch),
    // Moving a card shows at once; the refresh confirms it.
    onMutate: ({ id, patch }) => {
      client.setQueriesData<WorkItem[]>({ queryKey: [...keys.items, "query"] }, (now) =>
        now?.map((item) => (item.id === id ? { ...item, ...patch } : item)),
      );
    },
    onSettled: refresh,
  });
  const trash = useMutation({
    mutationFn: (id: string) => host.delete(itemPath(id)),
    onSuccess: refresh,
  });
  const archive = useMutation({
    mutationFn: (id: string) => host.post(`${itemPath(id)}/archive`),
    onSuccess: refresh,
  });
  return { create, update, trash, archive };
}

export function useViews() {
  const host = useHost();
  return useQuery({ queryKey: keys.views, queryFn: () => host.get<WorkView[]>("/api/work-views") });
}

export function useViewActions() {
  const host = useHost();
  const client = useQueryClient();
  const refresh = () => client.invalidateQueries({ queryKey: keys.views });
  return {
    create: useMutation({
      mutationFn: (body: { name: string; filters: WorkItemFilters; display: WorkViewDisplay }) =>
        host.post<WorkView>("/api/work-views", body),
      onSuccess: refresh,
    }),
    update: useMutation({
      mutationFn: ({
        id,
        ...body
      }: {
        id: string;
        filters: WorkItemFilters;
        display: WorkViewDisplay;
      }) => host.patch<WorkView>(`/api/work-views/${enc(id)}`, body),
      onSuccess: refresh,
    }),
    remove: useMutation({
      mutationFn: (id: string) => host.delete(`/api/work-views/${enc(id)}`),
      onSuccess: refresh,
    }),
  };
}

export function useRepositories() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("projects"),
    queryFn: () => host.get<Project[]>("/api/repositories"),
  });
}

export function useWorkflow(project: string | null) {
  const host = useHost();
  const client = useQueryClient();
  const path = `/api/repositories/${enc(project ?? "")}/work-states`;
  const key = keys.states(project ?? "");
  const states = useQuery({
    queryKey: key,
    queryFn: () => host.get<WorkState[]>(path),
    enabled: project !== null,
  });
  const set = (next: WorkState[]) => client.setQueryData(key, next);
  const refresh = () => client.invalidateQueries({ queryKey: key });
  return {
    states,
    add: useMutation({
      mutationFn: (body: { name: string; group: WorkStateGroup }) =>
        host.post<WorkState>(path, body),
      onSuccess: refresh,
    }),
    rename: useMutation({
      mutationFn: ({ id, ...patch }: { id: string; name?: string; group?: WorkStateGroup }) =>
        host.patch<WorkState>(`/api/work-states/${enc(id)}`, patch),
      onSuccess: refresh,
    }),
    reorder: useMutation({
      mutationFn: (ids: string[]) => host.put<WorkState[]>(`${path}/order`, { ids }),
      onSuccess: set,
    }),
  };
}

type Group = "cycles" | "modules" | "initiatives" | "releases";
const groupPath: Record<Group, string> = {
  cycles: "/api/work-cycles",
  modules: "/api/work-modules",
  initiatives: "/api/work-initiatives",
  releases: "/api/work-releases",
};
type GroupOf = {
  cycles: WorkCycle;
  modules: WorkModule;
  initiatives: WorkInitiative;
  releases: WorkRelease;
};

/** A list of item groups (cycles, modules, initiatives or releases) and its writes. */
export function useGroups<G extends Group>(group: G) {
  const host = useHost();
  const client = useQueryClient();
  const key = keys[group];
  const base = groupPath[group];
  const list = useQuery({ queryKey: key, queryFn: () => host.get<GroupOf[G][]>(base) });
  const refresh = () => client.invalidateQueries({ queryKey: key });
  return {
    list,
    create: useMutation({
      mutationFn: (body: Record<string, string | null>) => host.post<GroupOf[G]>(base, body),
      onSuccess: refresh,
    }),
    remove: useMutation({
      mutationFn: (id: string) => host.delete(`${base}/${enc(id)}`),
      onSuccess: refresh,
    }),
    addItem: useMutation({
      mutationFn: ({ id, number }: { id: string; number: number }) =>
        host.post(`${base}/${enc(id)}/items`, { number }),
      onSuccess: refresh,
    }),
    removeItem: useMutation({
      mutationFn: ({ id, item }: { id: string; item: string }) =>
        host.delete(`${base}/${enc(id)}/items/${enc(item)}`),
      onSuccess: refresh,
    }),
    /** Takes an item out of one group and puts it in another of the same list. */
    moveItem: useMutation({
      mutationFn: async ({
        from,
        to,
        item,
        number,
      }: {
        from: string;
        to: string;
        item: string;
        number: number;
      }) => {
        await host.post(`${base}/${enc(to)}/items`, { number });
        await host.delete(`${base}/${enc(from)}/items/${enc(item)}`);
      },
      onSettled: refresh,
    }),
  };
}

export function useBin(which: "trash" | "archived") {
  const host = useHost();
  const client = useQueryClient();
  const key = keys.bin(which);
  const list = useQuery({
    queryKey: key,
    queryFn: () => host.get<WorkItem[]>(`/api/work-items/${which}`),
  });
  const refresh = () =>
    Promise.all([
      client.invalidateQueries({ queryKey: key }),
      client.invalidateQueries({ queryKey: keys.items }),
    ]);
  return {
    list,
    restore: useMutation({
      mutationFn: (id: string) => host.post(`${itemPath(id)}/restore`),
      onSuccess: refresh,
    }),
    forget: useMutation({
      mutationFn: (id: string) => host.delete(`${itemPath(id)}/forever`),
      onSuccess: refresh,
    }),
    empty: useMutation({
      mutationFn: () => host.delete("/api/work-items/trash"),
      onSuccess: refresh,
    }),
  };
}

export function useRelations(id: string) {
  const host = useHost();
  const client = useQueryClient();
  const key = keys.relations(id);
  const path = `${itemPath(id)}/relations`;
  const relations = useQuery({ queryKey: key, queryFn: () => host.get<WorkItemRelations>(path) });
  const set = (next: WorkItemRelations) => client.setQueryData(key, next);
  const refresh = () => client.invalidateQueries({ queryKey: key });
  return {
    relations,
    add: useMutation({
      mutationFn: (body: { kind: WorkRelationKind; number: number }) =>
        host.post<WorkItemRelations>(path, body),
      onSuccess: set,
    }),
    remove: useMutation({
      mutationFn: ({ kind, other }: { kind: WorkRelationKind; other: string }) =>
        host.delete(`${path}/${kind}/${enc(other)}`),
      onSuccess: refresh,
    }),
    setParent: useMutation({
      mutationFn: (number: number | null) =>
        host.put<WorkItemRelations>(`${itemPath(id)}/parent`, { number }),
      onSuccess: set,
    }),
  };
}

export const STATES: WorkItemState[] = ["backlog", "todo", "in_progress", "done", "cancelled"];
export const PRIORITIES: WorkItemPriority[] = ["urgent", "high", "medium", "low", "none"];
export const GROUPS: WorkStateGroup[] = [
  "backlog",
  "unstarted",
  "started",
  "completed",
  "cancelled",
];

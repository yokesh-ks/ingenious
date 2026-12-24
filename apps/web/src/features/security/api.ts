import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  AskSecurityBot,
  Bot,
  CreateSecurityConnection,
  RequestSecuritySimulation,
  SecurityBotAccess,
  SecurityConnection,
  SecurityFinding,
  SecurityOverview,
  SecurityProvider,
  SecurityScan,
  SecurityScenario,
  SecuritySession,
  SecuritySimulation,
  SetFindingStatus,
  StartSecurityScan,
} from "@/protocol";

const enc = encodeURIComponent;

/** How often a list is read again while something in it is still running. */
export const LIVE_REFRESH_MS = 3000;
/** How often the sessions list is read, so pull request states stay current. */
export const SESSIONS_REFRESH_MS = 10_000;

export const isLiveScan = (s: SecurityScan) => s.state === "queued" || s.state === "running";
export const isLiveSimulation = (s: SecuritySimulation) =>
  s.state === "pending" || s.state === "running";
export const isSyncing = (c: SecurityConnection) => c.status === "syncing";

function useRefresh(...resources: string[]) {
  const queries = useQueryClient();
  return () => {
    for (const r of resources) void queries.invalidateQueries({ queryKey: hostKeys.all(r) });
  };
}

export function useOverview() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("security-overview"),
    queryFn: () => host.get<SecurityOverview>("/api/security/overview"),
  });
}

/** Findings or threats with one status; severities are filtered in the table. */
export function useFindings(threats: boolean, status: string) {
  const host = useHost();
  const kind = threats ? "threat" : "finding";
  return useQuery({
    queryKey: hostKeys.list("security-findings", { kind, status }),
    queryFn: () =>
      host.get<SecurityFinding[]>(`/api/security/findings?kind=${kind}&status=${enc(status)}`),
  });
}

export function useFindingActions(id: string) {
  const host = useHost();
  const refresh = useRefresh("security-findings", "security-overview");
  return {
    setStatus: useMutation({
      mutationFn: (body: SetFindingStatus) =>
        host.put<SecurityFinding>(`/api/security/findings/${enc(id)}/status`, body),
      onSuccess: refresh,
    }),
    link: useMutation({
      mutationFn: (workItemId: string | null) =>
        host.post<SecurityFinding>(`/api/security/findings/${enc(id)}/work-item`, {
          work_item_id: workItemId,
        }),
      onSuccess: refresh,
    }),
    fix: useMutation({
      mutationFn: () => host.post<SecuritySession>(`/api/security/findings/${enc(id)}/fix`, {}),
    }),
  };
}

export function useScans() {
  const host = useHost();
  const refresh = useRefresh("security-scans", "security-overview", "security-sessions");
  const list = useQuery({
    queryKey: hostKeys.list("security-scans"),
    queryFn: () => host.get<SecurityScan[]>("/api/security/scans"),
    refetchInterval: (q) => ((q.state.data ?? []).some(isLiveScan) ? LIVE_REFRESH_MS : false),
  });
  const start = useMutation({
    mutationFn: (body: StartSecurityScan) => host.post<SecurityScan>("/api/security/scans", body),
    onSuccess: refresh,
  });
  return { list, start };
}

export function useSimulations() {
  const host = useHost();
  const refresh = useRefresh("security-simulations", "security-overview");
  const list = useQuery({
    queryKey: hostKeys.list("security-simulations"),
    queryFn: () => host.get<SecuritySimulation[]>("/api/security/simulations"),
    refetchInterval: (q) => ((q.state.data ?? []).some(isLiveSimulation) ? LIVE_REFRESH_MS : false),
  });
  const scenarios = useQuery({
    queryKey: hostKeys.list("security-scenarios"),
    queryFn: () => host.get<SecurityScenario[]>("/api/security/scenarios"),
  });
  const request = useMutation({
    mutationFn: (body: RequestSecuritySimulation) =>
      host.post<SecuritySimulation>("/api/security/simulations", body),
    onSuccess: refresh,
  });
  const decide = useMutation({
    mutationFn: ({ id, verb }: { id: string; verb: "approve" | "reject" }) =>
      host.post<SecuritySimulation>(`/api/security/simulations/${enc(id)}/${verb}`, {}),
    onSuccess: refresh,
  });
  return { list, scenarios, request, decide };
}

export function useSecuritySessions() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("security-sessions"),
    queryFn: () => host.get<SecuritySession[]>("/api/security/sessions"),
    refetchInterval: SESSIONS_REFRESH_MS,
  });
}

export function useConnections() {
  const host = useHost();
  const refresh = useRefresh("security-connections", "security-findings", "security-overview");
  const list = useQuery({
    queryKey: hostKeys.list("security-connections"),
    queryFn: () => host.get<SecurityConnection[]>("/api/security/connections"),
    refetchInterval: (q) => ((q.state.data ?? []).some(isSyncing) ? LIVE_REFRESH_MS : false),
  });
  const providers = useQuery({
    queryKey: hostKeys.list("security-providers"),
    queryFn: () => host.get<SecurityProvider[]>("/api/security/providers"),
  });
  const add = useMutation({
    mutationFn: (body: CreateSecurityConnection) =>
      host.post<SecurityConnection>("/api/security/connections", body),
    onSuccess: refresh,
  });
  const sync = useMutation({
    mutationFn: (id: string) =>
      host.post<SecurityConnection>(`/api/security/connections/${enc(id)}/sync`, {}),
    onSuccess: refresh,
  });
  const remove = useMutation({
    mutationFn: (id: string) => host.delete(`/api/security/connections/${enc(id)}`),
    onSuccess: refresh,
  });
  return { list, providers, add, sync, remove };
}

export function useBotAccess() {
  const host = useHost();
  const refresh = useRefresh("security-bot");
  const access = useQuery({
    queryKey: hostKeys.list("security-bot"),
    queryFn: () => host.get<SecurityBotAccess>("/api/security/bot"),
  });
  const plan = useMutation({
    mutationFn: (value: string) =>
      host.put<SecurityBotAccess>("/api/security/plan", { plan: value }),
    onSuccess: refresh,
  });
  const ask = useMutation({
    mutationFn: (body: AskSecurityBot) => host.post<Bot>("/api/security/bot", body),
    onSuccess: refresh,
  });
  return { access, plan, ask };
}

/** The last part of a repository path, the name people know it by. */
export function shortName(path: string): string {
  const parts = path.replace(/[/\\]+$/, "").split(/[/\\]/);
  return parts.at(-1) || path;
}

export const SEVERITIES = ["critical", "high", "medium", "low", "info"] as const;

/** Worst first; unknown severities sort last. */
export function severityRank(severity: string): number {
  const at = (SEVERITIES as readonly string[]).indexOf(severity);
  return at < 0 ? SEVERITIES.length : at;
}

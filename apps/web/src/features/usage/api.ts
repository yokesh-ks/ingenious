import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import { saveBlob } from "@/lib/save";
import type {
  BudgetCaps,
  BudgetStatus,
  LocalMemory,
  ModelStats,
  UsageAccount,
  UsageBoardRow,
  UsageHistory,
} from "@/protocol";

/** How often meters are read again while the page is open. */
export const ACCOUNTS_REFRESH_MS = 60_000;
const accountsKey = hostKeys.list("usage");

export function useAccounts() {
  const host = useHost();
  const queries = useQueryClient();
  const after = (accounts: UsageAccount[]) => {
    queries.setQueryData(accountsKey, accounts);
    void queries.invalidateQueries({ queryKey: hostKeys.all("usage-history") });
    void queries.invalidateQueries({ queryKey: hostKeys.all("usage-board") });
  };
  const list = useQuery({
    queryKey: accountsKey,
    queryFn: () => host.get<UsageAccount[]>("/api/usage"),
    refetchInterval: ACCOUNTS_REFRESH_MS,
  });
  const refresh = useMutation({
    mutationFn: (provider?: string) =>
      host.post<UsageAccount[]>(
        provider
          ? `/api/usage/refresh?provider=${encodeURIComponent(provider)}`
          : "/api/usage/refresh",
        {},
      ),
    onSuccess: after,
  });
  const card = async () =>
    saveBlob(await host.download("/api/usage/card.png"), "ingenious-usage.png");
  return { list, refresh, card };
}

export function useHistory() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("usage-history"),
    queryFn: () => host.get<UsageHistory[]>("/api/usage/history"),
  });
}

export function useBoard() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("usage-board"),
    queryFn: () => host.get<UsageBoardRow[]>("/api/usage/board"),
  });
}

export function useBudget() {
  const host = useHost();
  const queries = useQueryClient();
  const status = useQuery({
    queryKey: hostKeys.list("usage-budget"),
    queryFn: () => host.get<BudgetStatus>("/api/usage/budget"),
  });
  const save = useMutation({
    mutationFn: (caps: BudgetCaps) => host.put<BudgetStatus>("/api/usage/budget", caps),
    onSuccess: (next) => queries.setQueryData(hostKeys.list("usage-budget"), next),
  });
  return { status, save };
}

export function useLocalMemory() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("usage-local"),
    queryFn: () => host.get<LocalMemory>("/api/usage/local"),
  });
}

export function useModelStats(days: number) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("model-stats", { days }),
    queryFn: () => host.get<ModelStats>(`/api/stats/models?days=${days}`),
  });
}

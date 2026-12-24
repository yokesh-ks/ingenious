import { QueryClient } from "@tanstack/react-query";
import { HostError } from "./client";

/**
 * The cache rules every screen shares:
 * - data stays fresh for 30 seconds; live events keep it current after that;
 * - a failed read retries twice, unless the host's answer was final (4xx);
 * - a read that failed stays failed when another screen mounts it, until a
 *   "Try again" or an event refetches it (stops screens that hide while
 *   loading from refetching in a loop);
 * - writes never retry on their own.
 */
export function makeQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 30_000,
        gcTime: 5 * 60_000,
        refetchOnWindowFocus: false,
        retryOnMount: false,
        retry: (count, error) => !(error instanceof HostError && error.permanent) && count < 2,
      },
      mutations: { retry: false },
    },
  });
}

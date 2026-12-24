import { QueryClient } from "@tanstack/react-query";
import { HostError } from "./client";

/**
 * The cache rules every screen shares:
 * - data stays fresh for 30 seconds; live events keep it current after that;
 * - a failed read retries twice, unless the host's answer was final (4xx);
 * - writes never retry on their own.
 */
export function makeQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 30_000,
        gcTime: 5 * 60_000,
        refetchOnWindowFocus: false,
        retry: (count, error) => !(error instanceof HostError && error.permanent) && count < 2,
      },
      mutations: { retry: false },
    },
  });
}

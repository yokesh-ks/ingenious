import { QueryClientProvider, useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, type ReactNode, useContext, useState } from "react";
import { HostClient, storedToken } from "./client";
import { hostKeys } from "./keys";
import { makeQueryClient } from "./query-client";

const HostContext = createContext<HostClient | null>(null);

/** Gives every view the host client and the query cache. */
export function HostProvider({ client, children }: { client?: HostClient; children: ReactNode }) {
  const [host] = useState(() => client ?? new HostClient({ token: storedToken() }));
  const [queries] = useState(makeQueryClient);
  return (
    <QueryClientProvider client={queries}>
      <HostContext.Provider value={host}>{children}</HostContext.Provider>
    </QueryClientProvider>
  );
}

/** The host client; views read data through queries built on it. */
export function useHost(): HostClient {
  const host = useContext(HostContext);
  if (!host) throw new Error("useHost needs a HostProvider");
  return host;
}

/** The handshake's outcome, shared by every view. */
export function useHandshake() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.handshake,
    queryFn: () => host.handshake(),
    staleTime: Number.POSITIVE_INFINITY,
  });
}

export { useQueryClient };

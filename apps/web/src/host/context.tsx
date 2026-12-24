import { QueryClientProvider, useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, Fragment, type ReactNode, useContext, useMemo, useState } from "react";
import { HostClient, storedHost, storedToken, storeHost } from "./client";
import { hostKeys } from "./keys";
import { makeQueryClient } from "./query-client";

type HostState = { client: HostClient; queries: ReturnType<typeof makeQueryClient> };

const HostContext = createContext<HostClient | null>(null);
const SwitchContext = createContext<{ base: string; switchTo: (base: string) => void } | null>(
  null,
);

function connect(base: string): HostState {
  return {
    client: new HostClient({ base, token: storedToken(base) }),
    queries: makeQueryClient(),
  };
}

/**
 * Gives every view the host client and the query cache. Switching hosts makes
 * a new client and an empty cache and remounts the screens, so none shows the
 * last host's data.
 */
export function HostProvider({ client, children }: { client?: HostClient; children: ReactNode }) {
  const [state, setState] = useState<HostState>(() =>
    client ? { client, queries: makeQueryClient() } : connect(storedHost()),
  );
  const switcher = useMemo(
    () => ({
      base: state.client.base,
      switchTo: (base: string) => {
        storeHost(base);
        setState((current) => {
          current.queries.clear();
          return connect(base);
        });
      },
    }),
    [state.client.base],
  );
  return (
    <QueryClientProvider client={state.queries}>
      <SwitchContext.Provider value={switcher}>
        <HostContext.Provider value={state.client}>
          {/* Every screen remounts on a new host, so no query keeps the old client. */}
          <Fragment key={state.client.base}>{children}</Fragment>
        </HostContext.Provider>
      </SwitchContext.Provider>
    </QueryClientProvider>
  );
}

/** Which host the app talks to, and a way to move to another ("" is the one that served it). */
export function useHostSwitch() {
  const value = useContext(SwitchContext);
  if (!value) throw new Error("useHostSwitch needs a HostProvider");
  return value;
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

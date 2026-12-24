import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  FirstRunChecklist,
  OllamaStatus,
  OpenProjectRequest,
  PairedDevice,
  PairRequest,
  Prerequisite,
  Project,
  ProviderKeyStatus,
  ProviderKeyTest,
  SetProviderKeyRequest,
} from "@/protocol";

const enc = encodeURIComponent;

export function usePrerequisites() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("prerequisites"),
    queryFn: () => host.get<Prerequisite[]>("/api/prerequisites"),
  });
}

export function useProviders() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("providers"),
    queryFn: () => host.get<ProviderKeyStatus[]>("/api/settings/providers"),
  });
}

export function useRepositories() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("repositories"),
    queryFn: () => host.get<Project[]>("/api/repositories"),
  });
}

export function useLocalModels() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("settings", "ollama"),
    queryFn: () => host.get<OllamaStatus>("/api/settings/ollama"),
    retry: false,
  });
}

export function useChecklist() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("onboarding", "checklist"),
    queryFn: () => host.get<FirstRunChecklist>("/api/onboarding/checklist"),
    refetchInterval: 10_000,
  });
}

/** Saves a provider's key, then tests it with a short call. */
export function useConnectProvider() {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: async ({ provider, key }: { provider: string; key: string }) => {
      const body: SetProviderKeyRequest = { key };
      await host.put<ProviderKeyStatus>(`/api/settings/providers/${enc(provider)}/key`, body);
      return host.post<ProviderKeyTest>(`/api/settings/providers/${enc(provider)}/key/test`);
    },
    onSettled: () => {
      void queries.invalidateQueries({ queryKey: hostKeys.all("providers") });
      void queries.invalidateQueries({ queryKey: hostKeys.all("onboarding") });
    },
  });
}

export function useOpenRepository() {
  const host = useHost();
  const queries = useQueryClient();
  return useMutation({
    mutationFn: (path: string) =>
      host.post<Project>("/api/repositories", { path } satisfies OpenProjectRequest),
    onSuccess: () => {
      void queries.invalidateQueries({ queryKey: hostKeys.all("repositories") });
      void queries.invalidateQueries({ queryKey: hostKeys.all("onboarding") });
    },
  });
}

/** Claims a pairing code for this browser. */
export function useClaimPairing() {
  const host = useHost();
  return useMutation({
    mutationFn: (code: string) =>
      host.post<PairedDevice>("/api/pairing/claim", {
        code: code.trim(),
        name: "Browser", // i18n: not translatable (the host lists this until renamed)
        platform: "web",
      } satisfies PairRequest),
  });
}

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { hostKeys, useHost } from "@/host";
import type {
  Bot,
  BotAuditEntry,
  BotChannel,
  BotChannelMessage,
  BotComputers,
  BotEngine,
  BotMemory,
  BotSessionMatch,
  BotVoiceReply,
  Gateway,
  GatewayChat,
  GatewayPairing,
  GatewaySender,
  Schedule,
  ScheduleRule,
  Session,
} from "@/protocol";

const enc = encodeURIComponent;
export const botPath = (id: string) => `/api/bots/${enc(id)}`;
export const channelPath = (id: string) => `/api/bot-channels/${enc(id)}`;
export const gatewayPath = (id: string) => `/api/gateways/${enc(id)}`;

/** A list at `path` with create (POST), save (PUT) and remove (DELETE) under `path/{id}`. */
function useCrud<T extends { id: string }>(
  resource: string,
  path: string,
  item: (id: string) => string,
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
      mutationFn: ({ id, body }: { id: string; body: object }) => host.put<T>(item(id), body),
      onSuccess: refresh,
    }),
    remove: useMutation({ mutationFn: (id: string) => host.delete(item(id)), onSuccess: refresh }),
  };
}

export const useBots = () => useCrud<Bot>("bots", "/api/bots", botPath);
export const useChannels = () =>
  useCrud<BotChannel>("bot-channels", "/api/bot-channels", channelPath);
export const useGateways = () => useCrud<Gateway>("gateways", "/api/gateways", gatewayPath);

export function useEngines() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("bot-engines"),
    queryFn: () => host.get<BotEngine[]>("/api/bots/engines"),
  });
}

export function useComputers() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("bot-computers"),
    queryFn: () => host.get<BotComputers>("/api/bots/computers"),
  });
}

/** Opens the bot's own chat, made the first time with its persona and model. */
export function useBotChat(id: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.detail("bot-chat", id),
    queryFn: () => host.post<Session>(`${botPath(id)}/chat`, {}),
    staleTime: Number.POSITIVE_INFINITY,
  });
}

export function useRoutines(id: string) {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("bot-routines", id);
  const path = `${botPath(id)}/routines`;
  const list = useQuery({ queryKey: key, queryFn: () => host.get<Schedule[]>(path) });
  const refresh = () =>
    Promise.all([
      client.invalidateQueries({ queryKey: key }),
      client.invalidateQueries({ queryKey: hostKeys.all("schedules") }),
    ]);
  return {
    list,
    create: useMutation({
      mutationFn: (body: { name: string; prompt: string; rule: ScheduleRule }) =>
        host.post<Schedule>(path, body),
      onSuccess: refresh,
    }),
    toggle: useMutation({
      mutationFn: ({ schedule, paused }: { schedule: string; paused: boolean }) =>
        host.post<Schedule>(`/api/schedules/${enc(schedule)}/${paused ? "resume" : "pause"}`),
      onSuccess: refresh,
    }),
  };
}

export function useBotMemory(id: string) {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("bot-memory", id);
  const memory = useQuery({
    queryKey: key,
    queryFn: () => host.get<BotMemory>(`${botPath(id)}/memory`),
  });
  const set = (next: BotMemory) => client.setQueryData(key, next);
  return {
    memory,
    saveProfile: useMutation({
      mutationFn: (profile: string) => host.put<BotMemory>(`${botPath(id)}/profile`, { profile }),
      onSuccess: set,
    }),
    editEntry: useMutation({
      mutationFn: ({ entry, text }: { entry: string; text: string }) =>
        host.put(`${botPath(id)}/memory/${enc(entry)}`, { text }),
      onSuccess: () => client.invalidateQueries({ queryKey: key }),
    }),
    removeEntry: useMutation({
      mutationFn: (entry: string) => host.delete(`${botPath(id)}/memory/${enc(entry)}`),
      onSuccess: () => client.invalidateQueries({ queryKey: key }),
    }),
  };
}

export function useSessionSearch(id: string, query: string) {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("bot-session-search", { id, query }),
    queryFn: () => host.get<BotSessionMatch[]>(`${botPath(id)}/sessions/search?q=${enc(query)}`),
    enabled: query.trim().length > 0,
  });
}

export const AUDIT_PAGE = 50;

export function useAudit(id: string) {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("bot-audit", id);
  const first = useQuery({
    queryKey: key,
    queryFn: () => host.get<BotAuditEntry[]>(`${botPath(id)}/audit?limit=${AUDIT_PAGE}`),
  });
  const older = useMutation({
    mutationFn: (before: number) =>
      host.get<BotAuditEntry[]>(`${botPath(id)}/audit?limit=${AUDIT_PAGE}&before=${before}`),
    onSuccess: (more) =>
      client.setQueryData<BotAuditEntry[]>(key, (now) => [...(now ?? []), ...more]),
  });
  const download = async () => {
    const file = await host.download(`${botPath(id)}/audit/export`);
    const link = document.createElement("a");
    link.href = URL.createObjectURL(file);
    link.download = `bot-audit-${id}.csv`;
    link.click();
    URL.revokeObjectURL(link.href);
  };
  return { first, older, download };
}

/** Sends recorded speech to the bot; the reply comes back as text, and spoken audio when asked. */
export function useVoice(id: string) {
  const host = useHost();
  return useMutation({
    mutationFn: ({ audio, format, speak }: { audio: Blob; format: string; speak: boolean }) =>
      host.put<BotVoiceReply>(`${botPath(id)}/voice?format=${enc(format)}&speak=${speak}`, audio),
  });
}

export function useChannelMessages(id: string) {
  const host = useHost();
  const client = useQueryClient();
  const key = hostKeys.detail("bot-channel-messages", id);
  const messages = useQuery({
    queryKey: key,
    queryFn: () => host.get<BotChannelMessage[]>(`${channelPath(id)}/messages`),
    refetchInterval: 3000,
  });
  return {
    messages,
    post: useMutation({
      mutationFn: (text: string) =>
        host.post<BotChannelMessage>(`${channelPath(id)}/messages`, { text }),
      onSuccess: () => client.invalidateQueries({ queryKey: key }),
    }),
    stop: useMutation({ mutationFn: () => host.post(`${channelPath(id)}/stop`) }),
  };
}

export function useGatewayPeople(id: string) {
  const host = useHost();
  const client = useQueryClient();
  const pairingsKey = hostKeys.detail("gateway-pairings", id);
  const sendersKey = hostKeys.detail("gateway-senders", id);
  const chatsKey = hostKeys.detail("gateway-chats", id);
  const refresh = () =>
    Promise.all(
      [pairingsKey, sendersKey, chatsKey].map((queryKey) => client.invalidateQueries({ queryKey })),
    );
  return {
    pairings: useQuery({
      queryKey: pairingsKey,
      queryFn: () => host.get<GatewayPairing[]>(`${gatewayPath(id)}/pairings`),
    }),
    senders: useQuery({
      queryKey: sendersKey,
      queryFn: () => host.get<GatewaySender[]>(`${gatewayPath(id)}/senders`),
    }),
    chats: useQuery({
      queryKey: chatsKey,
      queryFn: () => host.get<GatewayChat[]>(`${gatewayPath(id)}/chats`),
    }),
    approve: useMutation({
      mutationFn: (code: string) => host.post(`${gatewayPath(id)}/pairings/${enc(code)}`, null),
      onSuccess: refresh,
    }),
    decline: useMutation({
      mutationFn: (code: string) => host.delete(`${gatewayPath(id)}/pairings/${enc(code)}`),
      onSuccess: refresh,
    }),
    forgetSender: useMutation({
      mutationFn: (sender: string) => host.delete(`${gatewayPath(id)}/senders/${enc(sender)}`),
      onSuccess: refresh,
    }),
    forgetChat: useMutation({
      mutationFn: (chat: string) => host.delete(`${gatewayPath(id)}/chats/${enc(chat)}`),
      onSuccess: refresh,
    }),
  };
}

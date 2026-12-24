import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { ExternalLink, MessageSquare, RefreshCw, X } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { hostKeys, useHost } from "@/host";
import { relative, t } from "@/i18n";
import { usePlatform } from "@/platform";
import type { DiscoverFeed, DiscoverItem, DiscoverTopic, Session } from "@/protocol";

const enc = encodeURIComponent;

function useFeed() {
  const host = useHost();
  return useQuery({
    queryKey: hostKeys.list("discover"),
    queryFn: () => host.get<DiscoverFeed>("/api/discover"),
  });
}

/** Discover: news for the topics followed, from the user's own search instance, each opening its page or a chat. */
export function DiscoverPage() {
  const host = useHost();
  const platform = usePlatform();
  const queries = useQueryClient();
  const navigate = useNavigate();
  const feed = useFeed();
  const [topic, setTopic] = useState("");
  const refreshFeed = () => queries.invalidateQueries({ queryKey: hostKeys.list("discover") });
  const follow = useMutation({
    mutationFn: (name: string) => host.post<DiscoverTopic>("/api/discover/topics", { name }),
    onSuccess: () => {
      setTopic("");
      void refreshFeed();
    },
  });
  const unfollow = useMutation({
    mutationFn: (id: string) => host.delete(`/api/discover/topics/${enc(id)}`),
    onSuccess: refreshFeed,
  });
  const refresh = useMutation({
    mutationFn: () => host.post<DiscoverFeed>("/api/discover/refresh", {}),
    onSuccess: (next) => queries.setQueryData(hostKeys.list("discover"), next),
  });
  const chat = useMutation({
    mutationFn: (item: DiscoverItem) =>
      host.post<Session>(`/api/discover/items/${enc(item.id)}/chat`, {
        prompt: t("discover.chatPrompt"),
      }),
    onSuccess: (session) =>
      void navigate({ to: "/chats/$sessionId", params: { sessionId: session.id } }),
  });
  const topics = feed.data?.topics ?? [];
  const error = follow.error ?? unfollow.error ?? refresh.error ?? chat.error;
  return (
    <div className="mx-auto flex w-full max-w-4xl flex-col gap-6 px-6 py-8">
      <header className="flex flex-wrap items-start gap-3">
        <div className="min-w-0 flex-1">
          <h1 className="text-[length:var(--text-xl)] font-semibold">{t("discover.heading")}</h1>
          <p className="mt-1 text-sm text-ink-muted">{t("discover.description")}</p>
        </div>
        <Button
          variant="outline"
          className="gap-2"
          disabled={refresh.isPending || topics.length === 0}
          onClick={() => refresh.mutate()}
        >
          <RefreshCw aria-hidden className={refresh.isPending ? "size-4 animate-spin" : "size-4"} />
          {t("discover.refresh")}
        </Button>
      </header>
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          if (topic.trim()) follow.mutate(topic.trim());
        }}
      >
        <Input
          value={topic}
          onChange={(e) => setTopic(e.target.value)}
          placeholder={t("discover.topicPlaceholder")}
          aria-label={t("discover.topicLabel")}
          className="max-w-sm"
        />
        <Button type="submit" disabled={!topic.trim() || follow.isPending}>
          {t("discover.follow")}
        </Button>
      </form>
      {error && (
        <p role="alert" className="text-sm text-fault">
          {error.message}
        </p>
      )}
      {feed.isPending ? (
        <div className="flex flex-col gap-3">
          <Skeleton className="h-20" />
          <Skeleton className="h-20" />
        </div>
      ) : topics.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("discover.none")}</p>
      ) : (
        topics.map((t2) => {
          const items = (feed.data?.items ?? []).filter((item) => item.topic_id === t2.id);
          return (
            <section key={t2.id} aria-labelledby={`topic-${t2.id}`} className="flex flex-col gap-2">
              <div className="flex items-center gap-2">
                <h2 id={`topic-${t2.id}`} className="font-medium">
                  {t2.name}
                </h2>
                <span className="text-xs text-ink-faint">
                  {t2.fetched_at
                    ? t("discover.fetched", { when: relative(t2.fetched_at) })
                    : t("discover.notFetched")}
                </span>
                <Button
                  variant="ghost"
                  size="icon"
                  className="ml-auto size-7"
                  aria-label={t("discover.unfollow", { topic: t2.name })}
                  onClick={() => unfollow.mutate(t2.id)}
                >
                  <X aria-hidden className="size-4" />
                </Button>
              </div>
              {items.length === 0 ? (
                <p className="text-sm text-ink-muted">{t("discover.noItems")}</p>
              ) : (
                <ul className="flex flex-col divide-y divide-line rounded-lg border border-line bg-surface">
                  {items.map((item) => (
                    <li key={item.id} className="flex gap-3 p-3">
                      {item.thumbnail && (
                        <img
                          src={item.thumbnail}
                          alt=""
                          className="size-16 shrink-0 rounded object-cover"
                        />
                      )}
                      <div className="flex min-w-0 flex-1 flex-col gap-1">
                        <a
                          href={item.url}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="font-medium hover:underline"
                          onClick={(e) => {
                            if (
                              platform.kind === "desktop" &&
                              platform.openExternal(item.url).available
                            )
                              e.preventDefault();
                          }}
                        >
                          {item.title}
                          <ExternalLink aria-hidden className="ml-1 inline size-3 text-ink-faint" />
                        </a>
                        <p className="line-clamp-2 text-sm text-ink-muted">{item.snippet}</p>
                        <div className="flex items-center gap-2 text-xs text-ink-faint">
                          <span>{item.engine}</span>
                          <Button
                            variant="ghost"
                            size="sm"
                            className="ml-auto h-6 gap-1 px-2 text-xs"
                            disabled={chat.isPending}
                            onClick={() => chat.mutate(item)}
                          >
                            <MessageSquare aria-hidden className="size-3" />
                            {t("discover.chatAbout")}
                          </Button>
                        </div>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          );
        })
      )}
    </div>
  );
}

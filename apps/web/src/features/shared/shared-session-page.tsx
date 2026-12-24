import { useQuery } from "@tanstack/react-query";
import { Eye } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { EventSocket, LiveProvider, useHost } from "@/host";
import { t } from "@/i18n";
import type { SharedSession } from "@/protocol";
import { Transcript } from "../session/transcript/transcript";
import { useLiveSession } from "../session/use-live-session";

const enc = encodeURIComponent;

/**
 * /shared/:token: a session someone shared, read-only and live. It needs no
 * pairing; the link's token is the only key, and nothing can be sent or answered.
 */
export function SharedSessionPage({
  token,
  socket: given,
}: {
  token: string;
  socket?: EventSocket;
}) {
  const host = useHost();
  const about = useQuery({
    queryKey: ["shared", token],
    queryFn: () => host.get<SharedSession>(`/api/shared/${enc(token)}`),
    retry: false,
  });
  const [socket] = useState(
    () => given ?? new EventSocket({ url: host.socketUrl(`/api/shared/${enc(token)}/ws`) }),
  );
  if (about.isError) {
    return (
      <main className="grid min-h-dvh place-items-center p-8">
        <p role="alert" className="text-ink-muted">
          {t("share.sharedSessionPage.thisLinkDoesNotExist")}
        </p>
      </main>
    );
  }
  return (
    <main className="flex h-dvh flex-col bg-background">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line px-4">
        <Eye aria-hidden className="size-4 text-ink-muted" />
        <h1 className="min-w-0 flex-1 truncate font-medium">
          {about.data?.title || t("share.sharedSessionPage.sharedSession")}
        </h1>
        {about.data?.project_name && (
          <span className="text-sm text-ink-muted">{about.data.project_name}</span>
        )}
        <Badge variant="outline">{t("share.sharedSessionPage.readOnly")}</Badge>
      </header>
      {about.isPending ? (
        <p role="status" className="p-8 text-center text-sm text-ink-muted">
          {t("share.sharedSessionPage.connecting")}
        </p>
      ) : (
        <LiveProvider socket={socket} always>
          <SharedTranscript token={token} />
        </LiveProvider>
      )}
    </main>
  );
}

function SharedTranscript({ token }: { token: string }) {
  const live = useLiveSession(token, { shared: true });
  return (
    <Transcript
      session={live}
      readOnly
      emptyText={t("share.sharedSessionPage.nothingHasHappenedYet")}
    />
  );
}

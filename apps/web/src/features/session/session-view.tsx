import { Square } from "lucide-react";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { useSession } from "./api";
import { Transcript } from "./transcript/transcript";
import { useLiveSession } from "./use-live-session";

/** One session: its title, the live transcript and, while a turn runs, a way to stop it. */
export function SessionView({ sessionId }: { sessionId: string }) {
  const details = useSession(sessionId);
  const live = useLiveSession(sessionId);
  return (
    <section aria-labelledby="session-title" className="flex min-h-0 min-w-0 flex-1 flex-col">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line px-4">
        <h1 id="session-title" className="min-w-0 flex-1 truncate font-medium">
          {details.data?.title || t("web.chat.untitled")}
        </h1>
        {live.state.running && (
          <Button size="sm" variant="outline" onClick={live.stop} className="gap-1.5">
            <Square aria-hidden className="size-3 fill-current" />
            {t("web.session.stop")}
          </Button>
        )}
      </header>
      <Transcript session={live} />
    </section>
  );
}

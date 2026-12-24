import { t } from "@/i18n";
import { useSession } from "./api";
import { Composer } from "./composer/composer";
import { Transcript } from "./transcript/transcript";
import { useLiveSession } from "./use-live-session";

/** One session: its title, the live transcript and the composer. */
export function SessionView({ sessionId }: { sessionId: string }) {
  const details = useSession(sessionId);
  const live = useLiveSession(sessionId);
  return (
    <section aria-labelledby="session-title" className="flex min-h-0 min-w-0 flex-1 flex-col">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line px-4">
        <h1 id="session-title" className="min-w-0 flex-1 truncate font-medium">
          {details.data?.title || t("web.chat.untitled")}
        </h1>
      </header>
      <Transcript session={live} />
      <Composer session={live} details={details.data} />
    </section>
  );
}

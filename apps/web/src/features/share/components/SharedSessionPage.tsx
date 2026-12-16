import { EyeIcon } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import type { SharedSession } from "@/api/types";
import { Badge } from "@/components/ui/badge";
import SessionView from "@/features/session/components/SessionView";
import { useSession } from "@/features/session/hooks/use-session";
import { t } from "@/i18n";
import { shareApi, sharedSource } from "../api/share-api";

type About = { kind: "loading" } | { kind: "found"; session: SharedSession } | { kind: "gone" };

/**
 * A session seen through its read-only link: its history and live events,
 * with no composer and no way to answer approvals (PRD §6.2 Session
 * sharing). A revoked link shows that it no longer works.
 */
export default function SharedSessionPage({ token }: { token: string }) {
  const [about, setAbout] = useState<About>({ kind: "loading" });
  const source = useMemo(() => sharedSource(token), [token]);
  const { state, connected, loaded, hasOlder, loadingOlder, loadOlder } = useSession(token, {
    source,
  });

  useEffect(() => {
    let cancelled = false;
    shareApi.sharedSession(token).then(
      (session) => !cancelled && setAbout({ kind: "found", session }),
      () => !cancelled && setAbout({ kind: "gone" }),
    );
    return () => {
      cancelled = true;
    };
  }, [token]);

  // A link revoked while open drops its socket; reading it again tells.
  useEffect(() => {
    if (connected || about.kind !== "found") return;
    let cancelled = false;
    shareApi.sharedSession(token).catch(() => !cancelled && setAbout({ kind: "gone" }));
    return () => {
      cancelled = true;
    };
  }, [connected, about.kind, token]);

  if (about.kind === "gone") {
    return (
      <main className="flex h-svh items-center justify-center p-6 text-sm text-muted-foreground">
        {t("share.sharedSessionPage.thisLinkDoesNotExist")}
      </main>
    );
  }

  const title = about.kind === "found" ? about.session.title : "";
  const projectName = about.kind === "found" ? about.session.project_name : null;
  return (
    <main className="flex h-svh flex-col bg-background">
      <header className="flex h-12 shrink-0 items-center gap-3 border-b px-4">
        <div className="flex min-w-0 flex-col">
          <h1 className="truncate text-sm font-medium">
            {title || t("share.sharedSessionPage.sharedSession")}
          </h1>
          {projectName && <p className="truncate text-xs text-muted-foreground">{projectName}</p>}
        </div>
        <Badge variant="secondary" className="ml-auto shrink-0">
          <EyeIcon aria-hidden className="size-3" />
          {t("share.sharedSessionPage.readOnly")}
        </Badge>
      </header>
      <div className="flex min-h-0 flex-1 flex-col gap-2 p-4">
        {!connected && (
          <p role="status" className="text-center text-xs text-muted-foreground">
            {t("share.sharedSessionPage.connecting")}
          </p>
        )}
        {loaded && state.messages.length === 0 && (
          <p className="text-center text-sm text-muted-foreground">
            {t("share.sharedSessionPage.nothingHasHappenedYet")}
          </p>
        )}
        <div className="flex min-h-0 flex-1">
          <SessionView
            messages={state.messages}
            turns={state.turns}
            running={state.running}
            error={state.error}
            hasOlder={hasOlder}
            loadingOlder={loadingOlder}
            onLoadOlder={loadOlder}
          />
        </div>
      </div>
    </main>
  );
}

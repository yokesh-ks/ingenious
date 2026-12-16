import { ExternalLinkIcon, GlobeIcon, RefreshCwIcon } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { t } from "@/i18n";
import { PaneHeader, ToolButton } from "./pane-parts";

/** Where the server shows `port` for `sessionId`: its preview proxy, on
 * `localhost` only. `page` is a path inside the app, starting with `/`. */
export const previewUrl = (sessionId: string, port: number, page = "/") =>
  `/preview/${encodeURIComponent(sessionId)}/${port}/${page.replace(/^\/+/, "")}`;

/** A port number from what the user typed, or `null`. */
export function parsePort(text: string): number | null {
  const trimmed = text.trim().replace(/^:/, "");
  if (!/^\d+$/.test(trimmed)) return null;
  const port = Number(trimmed);
  return port >= 1 && port <= 65535 ? port : null;
}

/**
 * The Preview tab: a web app one of the session's commands started, shown
 * from its port through the Ingenious server. The address bar takes the
 * port; reload and open-in-new-tab act on the page shown.
 */
export default function PreviewTab({
  sessionId,
  port,
  page,
  onPort,
}: {
  sessionId: string;
  port?: number;
  /** The page inside the app, starting with `/`; its root when absent. */
  page?: string;
  onPort: (port: number) => void;
}) {
  const [text, setText] = useState(port ? String(port) : "");
  const [invalid, setInvalid] = useState(false);
  // Reloading remounts the frame: the page's origin is not the panel's.
  const [loads, setLoads] = useState(0);

  useEffect(() => {
    setText(port ? String(port) : "");
    setInvalid(false);
  }, [port]);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const next = parsePort(text);
    setInvalid(next === null);
    if (next === null) return;
    if (next === port) setLoads((n) => n + 1);
    else onPort(next);
  };

  const url = port ? previewUrl(sessionId, port, page) : null;

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-[1_1_auto] flex-col">
      <PaneHeader>
        <form onSubmit={submit} className="mr-2 flex min-w-0 flex-1 items-center gap-1.5">
          <GlobeIcon aria-hidden className="size-3.5 flex-none text-muted-foreground" />
          <span className="flex-none text-xs text-muted-foreground">
            {t("workspacePanel.previewTab.localhost")}
          </span>
          <input
            aria-label={t("workspacePanel.previewTab.port")}
            aria-invalid={invalid}
            inputMode="numeric"
            placeholder={t("workspacePanel.previewTab.port2")}
            value={text}
            onChange={(event) => setText(event.target.value)}
            className="h-7 w-24 min-w-0 rounded border-[0.5px] border-border bg-background px-2 text-xs outline-none focus-visible:ring-1 focus-visible:ring-ring aria-invalid:border-destructive"
          />
          {invalid && (
            <span className="truncate text-xs text-destructive">
              {t("workspacePanel.previewTab.enterAPortFrom1")}
            </span>
          )}
        </form>
        <ToolButton
          aria-label={t("workspacePanel.previewTab.reload")}
          title={t("workspacePanel.previewTab.reload")}
          disabled={!url}
          onClick={() => setLoads((n) => n + 1)}
        >
          <RefreshCwIcon aria-hidden />
        </ToolButton>
        {url ? (
          <a
            href={url}
            target="_blank"
            rel="noopener noreferrer"
            aria-label={t("workspacePanel.previewTab.openInNewTab")}
            title={t("workspacePanel.previewTab.openInNewTab")}
            className="inline-flex size-7 flex-none items-center justify-center rounded text-muted-foreground hover:bg-muted hover:text-foreground [&_svg]:size-[15px]"
          >
            <ExternalLinkIcon aria-hidden />
          </a>
        ) : (
          <ToolButton
            aria-label={t("workspacePanel.previewTab.openInNewTab")}
            title={t("workspacePanel.previewTab.openInNewTab")}
            disabled
          >
            <ExternalLinkIcon aria-hidden />
          </ToolButton>
        )}
      </PaneHeader>
      {url ? (
        <iframe
          key={`${url}#${loads}`}
          title={t("workspacePanel.previewTab.previewOfPort", { port })}
          src={url}
          className="min-h-0 w-full flex-1 border-0 bg-white"
        />
      ) : (
        <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 text-center text-[13px] text-muted-foreground">
          <GlobeIcon aria-hidden className="size-8 text-muted-foreground/40" strokeWidth={1.25} />
          <p className="m-0">{t("workspacePanel.previewTab.enterThePortOfA")}</p>
        </div>
      )}
    </div>
  );
}

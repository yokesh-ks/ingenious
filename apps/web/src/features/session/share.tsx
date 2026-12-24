import { Check, Copy, Globe, Share2 } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { useHost } from "@/host";
import { t } from "@/i18n";
import { usePlatform } from "@/platform";
import { useCreateShare, useRevokeShare, useShare } from "./actions-api";

/** The address a session's share link opens. */
export function shareUrl(origin: string, token: string): string {
  return `${origin.replace(/\/$/, "")}/shared/${encodeURIComponent(token)}`;
}

/** Makes, copies and revokes a session's read-only live link. */
export function ShareButton({ sessionId }: { sessionId: string }) {
  const host = useHost();
  const platform = usePlatform();
  const share = useShare(sessionId);
  const create = useCreateShare(sessionId);
  const revoke = useRevokeShare(sessionId);
  const [copied, setCopied] = useState(false);
  const token = share.data?.token;
  const url = token ? shareUrl(host.base || window.location.origin, token) : null;
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button variant="ghost" size="sm" className="h-7 gap-1.5">
          {token ? (
            <Globe aria-hidden className="size-3.5 text-cobalt" />
          ) : (
            <Share2 aria-hidden className="size-3.5" />
          )}
          {token ? t("share.shareSessionButton.shared") : t("share.shareSessionButton.share")}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" className="flex w-80 flex-col gap-3 text-sm">
        <p className="font-medium">{t("share.shareSessionButton.shareThisSession")}</p>
        <p className="text-ink-muted">{t("share.shareSessionButton.anyoneWithTheLinkCan")}</p>
        {url ? (
          <>
            <div className="flex gap-2">
              <Input
                readOnly
                value={url}
                aria-label={t("share.shareSessionButton.shareLink")}
                className="font-mono text-xs"
              />
              <Button
                variant="outline"
                size="icon"
                aria-label={t("share.shareSessionButton.copyLink")}
                onClick={() =>
                  void platform.copyText(url).then((done) => {
                    if (done.available) setCopied(true);
                  })
                }
              >
                {copied ? (
                  <Check aria-hidden className="size-4 text-done" />
                ) : (
                  <Copy aria-hidden className="size-4" />
                )}
              </Button>
            </div>
            <Button
              variant="ghost"
              size="sm"
              className="self-start text-fault"
              disabled={revoke.isPending}
              onClick={() => revoke.mutate()}
            >
              {t("share.shareSessionButton.revokeLink")}
            </Button>
          </>
        ) : (
          <Button
            size="sm"
            className="self-start"
            disabled={create.isPending}
            onClick={() => create.mutate()}
          >
            {t("share.shareSessionButton.createLink")}
          </Button>
        )}
        {revoke.isSuccess && !token && (
          <p className="text-ink-muted">{t("share.shareSessionButton.linkRevoked")}</p>
        )}
        {create.error && (
          <p role="alert" className="text-fault">
            {t("share.shareSessionButton.couldNotShare", { error: create.error.message })}
          </p>
        )}
        {revoke.error && (
          <p role="alert" className="text-fault">
            {t("share.shareSessionButton.couldNotRevoke", { error: revoke.error.message })}
          </p>
        )}
      </PopoverContent>
    </Popover>
  );
}
